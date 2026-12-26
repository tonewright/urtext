// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::mesh::{Layout, Lod, Section, Tail, RAYS_HEADER};
use crate::packed::Packed;
use crate::vertices::{self, Vertices};
use urtext_cursor::{Cursor, Refused};

const MOST_INFLUENCES: usize = 12;

/// A bone moving a vertex.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Influence {
    /// Its place in its section's bone list.
    pub local: u16,
    /// The skeleton's bone.
    pub bone: u16,
    /// Its weight out of 65,535.
    pub weight: u16,
}

impl Influence {
    /// Its weight out of 1.
    pub fn share(self) -> f64 {
        f64::from(self.weight) / 65535.0
    }
}

/// A level's buffers as the GPU reads them, each section's vertices among them.
#[derive(Debug)]
pub struct Buffers<'a> {
    index: u8,
    indices: &'a [u8],
    vertices: Vertices<'a>,
    colours: &'a [u8],
    // Empty of a static mesh.
    skin: Skin<'a>,
    // Which level of its skeletal mesh it is; none of a static one's.
    level: Option<usize>,
    // What comes after them in Unreal 5, and how that is written.
    rest: Option<(&'a [u8], Tail)>,
}

// The bones moving each vertex and their weights: all of a vertex's bones, then its weights.
#[derive(Debug, Default)]
struct Skin<'a> {
    data: &'a [u8],
    // Of each vertex, or where they vary at most.
    influences: usize,
    // Of each vertex, how many and where its first is, where they vary.
    looked: Option<&'a [[u8; 4]]>,
    wide_bones: bool,
    wide_weights: bool,
}

impl<'a> Skin<'a> {
    fn size(&self, influences: usize) -> usize {
        influences * (2 + usize::from(self.wide_bones) + usize::from(self.wide_weights))
    }

    // Whether it holds each of `vertices`.
    fn fits(&self, vertices: usize) -> bool {
        match self.looked {
            None => (1..=MOST_INFLUENCES).contains(&self.influences) && vertices.checked_mul(self.size(self.influences)) == Some(self.data.len()),
            Some(_) => (0..vertices).all(|vertex| self.of(vertex).is_some()),
        }
    }

    // The bones and the weights of `vertex`.
    fn of(&self, vertex: usize) -> Option<(&'a [u8], &'a [u8])> {
        let (at, influences) = match self.looked {
            None => (vertex.checked_mul(self.size(self.influences))?, self.influences),
            Some(looked) => {
                let word = u32::from_le_bytes(*looked.get(vertex)?);
                ((word >> 8) as usize, (word & 0xff) as usize)
            }
        };
        let own = self.data.get(at..at.checked_add(self.size(influences))?)?;
        Some(own.split_at(if self.wide_bones { 2 * influences } else { influences }))
    }
}

impl<'a> Buffers<'a> {
    /// The bytes one index takes, 2 or 4.
    pub fn index_size(&self) -> u8 {
        self.index
    }

    /// Its indices, three a triangle, of every section: [`Buffers::section_indices`] reads one's.
    pub fn indices(&self) -> &'a [u8] {
        self.indices
    }

    /// Its positions, three floats a vertex: in centimetres, Z up, in the engine's left-handed space.
    pub fn positions(&self) -> &'a [u8] {
        self.vertices.positions
    }

    /// How many vertices it holds.
    pub fn vertex_count(&self) -> u32 {
        self.vertices.count() as u32
    }

    /// Its tangents and normals, one of each a vertex: four numbers from -1 to 1, the last of a normal its bitangent's sign.
    pub fn tangents(&self) -> &'a [u8] {
        self.vertices.tangents
    }

    /// The bytes one tangent or normal takes: 4, a signed byte a number, or 8, two bytes a number.
    pub fn tangent_size(&self) -> u8 {
        if self.vertices.fine { 8 } else { 4 }
    }

    /// How many texture coordinates each vertex has.
    pub fn uv_channels(&self) -> u32 {
        self.vertices.channels
    }

    /// Its texture coordinates, all of a vertex's together.
    pub fn uvs(&self) -> &'a [u8] {
        self.vertices.coordinates
    }

    /// The bytes one texture coordinate takes: 4, two halves, or 8, two floats.
    pub fn uv_size(&self) -> u8 {
        if self.vertices.whole { 8 } else { 4 }
    }

    /// A static mesh's vertex colours, a byte each of blue, green, red and alpha; empty where it has none, and of a skeletal
    /// mesh, whose own are not read.
    pub fn colours(&self) -> &'a [u8] {
        self.colours
    }

    /// The indices `section` draws, three a triangle, each a vertex's number in the whole level: its
    /// [`base_vertex`](Section::base_vertex) is in them. They are the file's word: one may lie past the last vertex, for which
    /// [`Buffers::position`] gives none.
    pub fn section_indices(&self, section: &Section) -> impl ExactSizeIterator<Item = u32> + use<'a> {
        let wide = usize::from(self.index);
        let drawn = section.first as usize * wide..(section.first as usize + section.count as usize) * wide;
        self.indices.get(drawn).unwrap_or_default().chunks_exact(wide).map(|index| match *index {
            [a, b] => u16::from_le_bytes([a, b]).into(),
            [a, b, c, d] => u32::from_le_bytes([a, b, c, d]),
            _ => 0,
        })
    }

    /// The position of vertex `n`; none past the last, as with what follows.
    pub fn position(&self, n: u32) -> Option<[f32; 3]> {
        self.vertices.position(n as usize)
    }

    /// The tangent of vertex `n`.
    pub fn tangent(&self, n: u32) -> Option<[f32; 3]> {
        self.vertices.vector(2 * n as usize).map(|[x, y, z, _]| [x, y, z])
    }

    /// The normal of vertex `n`, and its bitangent's sign: the bitangent is the normal crossed with the tangent, times it.
    pub fn normal(&self, n: u32) -> Option<[f32; 4]> {
        self.vertices.vector(2 * n as usize + 1)
    }

    /// The texture coordinate of vertex `n` in `channel`, from the top left.
    pub fn uv(&self, n: u32, channel: u32) -> Option<[f32; 2]> {
        self.vertices.uv(n as usize, channel)
    }

    /// The colour of vertex `n`, red, green, blue and alpha; none where [`Buffers::colours`] has none.
    pub fn colour(&self, n: u32) -> Option<[u8; 4]> {
        self.colours.as_chunks().0.get(n as usize).map(|&[b, g, r, a]| [r, g, b, a])
    }

    pub(crate) fn level(&self) -> Option<usize> {
        self.level
    }

    /// How far each of its mesh's `targets` morph targets moves its vertices; none where its cook packed that nowhere here.
    pub(crate) fn packed(&self, targets: usize) -> Result<Option<Packed<'a>>, Refused> {
        let Some((rest, tail)) = self.rest else { return Ok(None) };
        let mut c = Cursor::new(rest);
        if self.skin.looked.is_none() {
            c.skip(2 + 4)?;
            vertices::array(&mut c, 4)?;
        }
        if tail.coloured {
            vertices::colours(&mut c, self.vertices.count())?;
        }
        if tail.cloth {
            c.skip(2)?;
            vertices::array(&mut c, 0)?;
            c.list(4 * 3)?;
        }
        for _ in 0..c.count()? {
            if tail.paid { _ = c.fstring()? } else { c.skip(8)? }
            c.list(1)?;
            c.list(1)?;
            c.skip(1)?;
            c.list(4 + 4)?;
        }
        if tail.headed {
            c.skip(RAYS_HEADER)?;
            vertices::array(&mut c, 1)?;
        } else {
            c.list(1)?;
        }
        if !c.bool()? {
            return Ok(None);
        }
        Packed::read(&mut c, targets).map(Some)
    }

    /// The bones moving vertex `vertex` of `section`, those of no weight left out; none where the vertex is not in its
    /// buffers, and of a static mesh.
    pub fn influences<'s>(&'s self, section: &'s Section, vertex: u32) -> impl Iterator<Item = Influence> + 's {
        let (bones, weights) = self.skin.of(vertex as usize).unwrap_or_default();
        let (wide_bones, wide_weights) = (self.skin.wide_bones, self.skin.wide_weights);
        let at = |bytes: &[u8], k: usize, wide: bool| if wide { u16::from_le_bytes([bytes[2 * k], bytes[2 * k + 1]]) } else { bytes[k].into() };
        (0..if wide_weights { weights.len() / 2 } else { weights.len() }).filter_map(move |k| {
            // A byte of 255 is all of it, as the two of 65,535 are.
            let weight = at(weights, k, wide_weights) * if wide_weights { 1 } else { 257 };
            if weight == 0 {
                return None;
            }
            let local = at(bones, k, wide_bones);
            Some(Influence { local, bone: *section.bones.get(usize::from(local))?, weight })
        })
    }
}

impl Lod {
    /// Its buffers, out of the bytes at its [`Lod::place`]; refused where a section's vertices or indices lie past them.
    pub fn buffers<'p>(&self, bytes: &'p [u8]) -> Result<Buffers<'p>, Refused> {
        let mut c = Cursor::new(bytes);
        c.skip(2)?;
        let read = match self.layout {
            Layout::Skeletal { level, finer, tail } => {
                let index = c.u8()?;
                let indices = vertices::array(&mut c, usize::from(index))?;
                let vertices = vertices::read(&mut c)?;
                c.skip(2)?;
                let (skin, skinned) = skin(&mut c, finer)?;
                if skinned as usize != vertices.count() || !skin.fits(vertices.count()) {
                    return Err(Refused::Layout("a level's skin"));
                }
                Buffers { index, indices, vertices, colours: &[], skin, level: Some(level), rest: tail.zip(c.take(c.left()).ok()).map(|(tail, rest)| (rest, tail)) }
            }
            Layout::Static => {
                let vertices = vertices::read(&mut c)?;
                let colours = vertices::colours(&mut c, vertices.count())?;
                let (index, indices) = vertices::indices(&mut c)?;
                Buffers { index, indices, vertices, colours, skin: Skin::default(), level: None, rest: None }
            }
        };
        let indexed = |s: &Section| s.count == 0 || s.first.checked_add(s.count).is_some_and(|end| end as usize <= read.indices.len() / usize::from(read.index).max(1));
        let within = |s: &Section| indexed(s) && (s.vertices == 0 || s.base_vertex.checked_add(s.vertices).is_some_and(|end| end <= read.vertex_count()));
        if !matches!(read.index, 2 | 4) || !self.sections.iter().all(within) {
            return Err(Refused::Layout("a level's buffers"));
        }
        Ok(read)
    }
}

// The skin, and how many vertices it says it has.
fn skin<'a>(c: &mut Cursor<'a>, finer: bool) -> Result<(Skin<'a>, u32), Refused> {
    let varying = c.bool()?;
    let influences = c.u32()? as usize;
    c.skip(4)?;
    let vertices = c.u32()?;
    let wide_bones = c.bool()?;
    let wide_weights = finer && c.bool()?;
    let data = vertices::array(c, 1)?;
    let looked = match varying {
        true => {
            c.skip(2 + 4)?;
            Some(vertices::array(c, 4)?.as_chunks().0)
        }
        false => None,
    };
    Ok((Skin { data, influences, looked, wide_bones, wide_weights }, vertices))
}
