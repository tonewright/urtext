// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use urtext_cursor::Refused;
use urtext_trees::Struct;

use crate::fields::{floats, within, Found, Needs};
use crate::shape::{shapes, Shape};
use crate::vertices::{Layout, Vertices};
use crate::Data;

/// How the indices of a [`Section`] make shapes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Topology {
    /// Three for each triangle, clockwise as seen from its front.
    Triangles,
    /// A strip, each index after the second making a triangle with the two before it. Every other triangle is counter-clockwise.
    TriangleStrip,
    /// Four for each quad.
    Quads,
    /// Two for each line.
    Lines,
    /// A line through every index.
    LineStrip,
    /// One for each point.
    Points,
}

/// A part of a mesh that is drawn with one material (a submesh).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Section {
    /// What its indices make.
    pub topology: Topology,
    /// The number of its indices.
    pub count: u32,
    /// The first vertex it uses.
    pub first_vertex: u32,
    /// The number of vertices from that one on that it uses. They may be past the mesh's last, as the file is not checked for it.
    pub vertices: u32,
    // Its first index in the index buffer, and the number that the engine adds to each.
    first: u32,
    base: u32,
}

/// A mesh (`Mesh`), the shape of a model or of a part of one.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct Mesh<'v> {
    /// Its name.
    pub name: &'v str,
    /// Its sections. A renderer has a material for each, in the same order.
    pub sections: Vec<Section>,
    /// For each bone, the CRC-32 of its path: the names of its objects from below the root of the model to the bone, with a
    /// `/` between them. It is 0 for that root itself. Empty if no bone moves the mesh, or if the mesh does not say which do.
    pub bone_hashes: Vec<u32>,
    /// For each bone, the matrix that takes a vertex from the mesh's space to the bone's, in rows.
    pub bind_poses: Vec<[[f32; 4]; 4]>,
    /// Its blend shapes.
    pub shapes: Vec<Shape<'v>>,
    /// Where its vertices lie. [`Mesh::vertices`] reads them.
    pub data: Data<'v>,
    /// Whether some vertices are moved by more than four bones. [`Vertices::influences`] then gives the first four.
    pub more_influences: bool,
    layout: Layout,
    indices: &'v [u8],
    wide: bool,
}

impl<'v> Mesh<'v> {
    /// The numbers of the classes that [`Mesh::read`] reads.
    pub const CLASSES: &'static [i32] = &[43];

    /// Reads `object` as a mesh. Returns `None` if it is of another class. Fails with [`Refused::Unsupported`] if the mesh
    /// was written by an engine before Unity 2019, or is compressed (*Mesh Compression* in the editor).
    pub fn read(object: &Struct<'v>) -> Result<Option<Mesh<'v>>, Refused> {
        if object.type_name() != "Mesh" {
            return Ok(None);
        }
        let object = Found::of(object);
        let vertices = object.part("m_VertexData")?;
        let layout = within("m_VertexData", Layout::read(&vertices))?;
        if within("m_CompressedMesh", object.part("m_CompressedMesh")?.part("m_Vertices").and_then(|packed| packed.number("m_NumItems")))? > 0 {
            return Err(Refused::unsupported("a compressed mesh"));
        }
        let wide = match object.number("m_IndexFormat")? {
            0 => false,
            1 => true,
            _ => return Err(Refused::Malformed("m_IndexFormat")),
        };
        let sections = within("m_SubMeshes", object.parts("m_SubMeshes")?.map(|part| section(&part?, wide)).collect())?;
        Ok(Some(Mesh {
            name: object.text("m_Name")?,
            sections,
            bone_hashes: object.packed("m_BoneNameHashes")?.iter().map(|&hash| u32::from_le_bytes(hash)).collect(),
            bind_poses: object.packed::<64>("m_BindPose")?.iter().map(|matrix| {
                let all: [f32; 16] = floats(matrix);
                std::array::from_fn(|row| std::array::from_fn(|column| all[row * 4 + column]))
            }).collect(),
            shapes: within("m_Shapes", shapes(&object))?,
            data: Data::of(&object, vertices.bytes("m_DataSize")?)?,
            more_influences: !within("m_VariableBoneCountWeights", object.part("m_VariableBoneCountWeights")?.array("m_Data"))?.is_empty(),
            layout,
            indices: object.bytes("m_IndexBuffer")?,
            wide,
        }))
    }

    /// The number of vertices that the mesh states. Its file may hold fewer, which [`Mesh::vertices`] refuses.
    pub fn vertex_count(&self) -> u32 {
        self.layout.count()
    }

    /// Returns the vertices from the bytes that lie at [`Mesh::data`]. Fails with [`Refused::Malformed`] if they are too few.
    pub fn vertices<'b>(&self, bytes: &'b [u8]) -> Result<Vertices<'b>, Refused> {
        self.layout.vertices(bytes)
    }

    /// Returns the indices of a section, each the number of a vertex of the mesh. Fails with [`Refused::Malformed`] if they lie
    /// outside the index buffer. An index may be past the last vertex, as the file is not checked for it.
    /// Sections can share indices, so a small file can give any number of them.
    pub fn indices(&self, section: &Section) -> Result<impl ExactSizeIterator<Item = u32> + use<'v>, Refused> {
        let (size, base) = (if self.wide { 4 } else { 2 }, section.base);
        let end = section.first.checked_add(section.count).and_then(|end| (end as usize).checked_mul(size));
        let own = end.and_then(|end| self.indices.get(section.first as usize * size..end)).ok_or(Refused::Malformed("m_IndexBuffer"))?;
        Ok(own.chunks_exact(size).map(move |index| {
            let index = if let [a, b, c, d] = *index { u32::from_le_bytes([a, b, c, d]) } else { u16::from_le_bytes([index[0], index[1]]).into() };
            index.wrapping_add(base)
        }))
    }
}

fn section(part: &Struct, wide: bool) -> Result<Section, Refused> {
    let (byte, size) = (part.number("firstByte")?, if wide { 4 } else { 2 });
    let topology = match part.number("topology")? {
        0 => Topology::Triangles,
        1 => Topology::TriangleStrip,
        2 => Topology::Quads,
        3 => Topology::Lines,
        4 => Topology::LineStrip,
        5 => Topology::Points,
        _ => return Err(Refused::Malformed("topology")),
    };
    if byte % size != 0 {
        return Err(Refused::Malformed("firstByte"));
    }
    Ok(Section {
        topology,
        first: byte / size,
        count: part.number("indexCount")?,
        base: part.number("baseVertex")?,
        first_vertex: part.number("firstVertex")?,
        vertices: part.number("vertexCount")?,
    })
}
