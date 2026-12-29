// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::mesh::{Layout, Lod, Section, Tail, RAYS_HEADER};
use crate::packed::Packed;
use crate::stripped;
use crate::vertices::{self, Vertices};
use urtext_cursor::{Cursor, Refused};
use urtext_fields::Fields;

const MOST_INFLUENCES: usize = 12;

/// A bone that moves a vertex, and its weight.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Influence {
    /// The bone's index in [`Section::bones`].
    pub local: u16,
    /// The bone's index in the mesh's skeleton.
    pub bone: u16,
    /// The weight, from 0 to 65,535.
    pub weight: u16,
}

impl Influence {
    /// Returns the weight as a number from 0 to 1.
    pub fn share(self) -> f64 {
        f64::from(self.weight) / 65535.0
    }
}

/// The vertex and index buffers of one level of detail, as the GPU reads them. All of the level's sections share them.
#[derive(Debug)]
pub struct Buffers<'a> {
    index: u8,
    indices: &'a [u8],
    vertices: Vertices<'a>,
    colours: &'a [u8],
    skin: Skin<'a>,
    level: Option<usize>,
    // Unreal 5 only: the bytes after the skin weights, and how they are laid out.
    rest: Option<(&'a [u8], Tail)>,
}

// The data holds all of a vertex's bones, then its weights, then the next vertex's.
#[derive(Debug, Default)]
struct Skin<'a> {
    data: &'a [u8],
    // How many bones each vertex has, or the most one has if the number varies.
    influences: usize,
    // Only if that number varies: a word for each vertex, its low byte the number and the rest the offset of its data.
    looked: Option<&'a [[u8; 4]]>,
    wide_bones: bool,
    wide_weights: bool,
}

impl<'a> Skin<'a> {
    fn size(&self, influences: usize) -> usize {
        influences * (2 + usize::from(self.wide_bones) + usize::from(self.wide_weights))
    }

    fn fits(&self, vertices: usize) -> bool {
        match self.looked {
            None => (1..=MOST_INFLUENCES).contains(&self.influences) && vertices.checked_mul(self.size(self.influences)) == Some(self.data.len()),
            Some(_) => (0..vertices).all(|vertex| self.of(vertex).is_some()),
        }
    }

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
    /// Returns the size of one index in bytes, 2 or 4.
    pub fn index_size(&self) -> u8 {
        self.index
    }

    /// Returns the index buffer, three indices per triangle. [`Buffers::section_indices`] decodes those of a section.
    pub fn indices(&self) -> &'a [u8] {
        self.indices
    }

    /// Returns the positions, three `f32` per vertex, in centimetres: the engine's left-handed space, with Z up.
    pub fn positions(&self) -> &'a [u8] {
        self.vertices.positions
    }

    /// Returns the number of vertices.
    pub fn vertex_count(&self) -> u32 {
        self.vertices.count() as u32
    }

    /// Returns the tangent and the normal of each vertex in turn, each four signed normalized numbers from -1 to 1. The
    /// fourth of a normal is the sign of the bitangent.
    pub fn tangents(&self) -> &'a [u8] {
        self.vertices.tangents
    }

    /// Returns the size of one tangent or normal in bytes: 4 (an `i8` per number) or 8 (an `i16` per number).
    pub fn tangent_size(&self) -> u8 {
        if self.vertices.fine { 8 } else { 4 }
    }

    /// Returns the number of texture coordinate channels per vertex.
    pub fn uv_channels(&self) -> u32 {
        self.vertices.channels
    }

    /// Returns the texture coordinates, all channels of a vertex together.
    pub fn uvs(&self) -> &'a [u8] {
        self.vertices.coordinates
    }

    /// Returns the size of one texture coordinate in bytes: 4 (two half floats) or 8 (two `f32`).
    pub fn uv_size(&self) -> u8 {
        if self.vertices.whole { 8 } else { 4 }
    }

    /// Returns the vertex colours, one byte each of blue, green, red and alpha. Empty if the mesh has none.
    pub fn colours(&self) -> &'a [u8] {
        self.colours
    }

    /// Returns the indices that `section` draws, three per triangle. Each is a vertex number in the whole level, so
    /// [`Section::base_vertex`] must not be added. An index may be past the last vertex, as the file is not checked for
    /// it: [`Buffers::position`] then returns `None`.
    pub fn section_indices(&self, section: &Section) -> impl ExactSizeIterator<Item = u32> + use<'a> {
        let wide = usize::from(self.index);
        let drawn = section.first as usize * wide..(section.first as usize + section.count as usize) * wide;
        self.indices.get(drawn).unwrap_or_default().chunks_exact(wide).map(|index| match *index {
            [a, b] => u16::from_le_bytes([a, b]).into(),
            [a, b, c, d] => u32::from_le_bytes([a, b, c, d]),
            _ => 0,
        })
    }

    /// Returns the position of vertex `n`, or `None` past the last vertex.
    pub fn position(&self, n: u32) -> Option<[f32; 3]> {
        self.vertices.position(n as usize)
    }

    /// Returns the tangent of vertex `n`, or `None` past the last vertex.
    pub fn tangent(&self, n: u32) -> Option<[f32; 3]> {
        self.vertices.vector(2 * n as usize).map(|[x, y, z, _]| [x, y, z])
    }

    /// Returns the normal of vertex `n` and the sign of its bitangent, or `None` past the last vertex. The bitangent is
    /// the cross product of normal and tangent, times that sign.
    pub fn normal(&self, n: u32) -> Option<[f32; 4]> {
        self.vertices.vector(2 * n as usize + 1)
    }

    /// Returns the texture coordinate of vertex `n`, from the top left, or `None` if there is no such vertex or
    /// channel.
    pub fn uv(&self, n: u32, channel: u32) -> Option<[f32; 2]> {
        self.vertices.uv(n as usize, channel)
    }

    /// Returns the colour of vertex `n` as red, green, blue and alpha, or `None` if [`Buffers::colours`] lacks it.
    pub fn colour(&self, n: u32) -> Option<[u8; 4]> {
        self.colours.as_chunks().0.get(n as usize).map(|&[b, g, r, a]| [r, g, b, a])
    }

    pub(crate) fn level(&self) -> Option<usize> {
        self.level
    }

    pub(crate) fn packed(&self, targets: usize) -> Result<Option<Packed<'a>>, Refused> {
        let Some((rest, tail)) = self.rest else { return Ok(None) };
        let mut c = Cursor::new(rest);
        if tail.cloth {
            c.skip(stripped::SIZE)?;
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

    /// Returns the bones that move `vertex`, a vertex of `section` numbered in the whole level. Bones with a weight of
    /// 0 or not in [`Section::bones`] are left out. Yields nothing for a static mesh or a vertex past the last.
    pub fn influences<'s>(&'s self, section: &'s Section, vertex: u32) -> impl Iterator<Item = Influence> + 's {
        let (bones, weights) = self.skin.of(vertex as usize).unwrap_or_default();
        let (wide_bones, wide_weights) = (self.skin.wide_bones, self.skin.wide_weights);
        let at = |bytes: &[u8], k: usize, wide: bool| if wide { u16::from_le_bytes([bytes[2 * k], bytes[2 * k + 1]]) } else { bytes[k].into() };
        (0..if wide_weights { weights.len() / 2 } else { weights.len() }).filter_map(move |k| {
            // Scales a weight of one byte to two: 255 becomes 65,535.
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
    /// Reads the level's buffers from the bytes at [`Lod::place`]. Fails with [`Refused::Malformed`] if a section's
    /// vertices or indices lie outside the buffers.
    pub fn buffers<'p>(&self, bytes: &'p [u8]) -> Result<Buffers<'p>, Refused> {
        let mut c = Cursor::new(bytes);
        c.skip(stripped::SIZE)?;
        let read = match self.layout {
            Layout::Skeletal { level, finer, coloured, tail } => {
                let index = c.u8()?;
                let indices = vertices::array(&mut c, usize::from(index))?;
                let vertices = vertices::read(&mut c)?;
                c.skip(stripped::SIZE)?;
                let (skin, skinned) = skin(&mut c, finer)?;
                if skinned as usize != vertices.count() || !skin.fits(vertices.count()) {
                    return Err(Refused::Malformed("a level's skin"));
                }
                // A skin of one size per vertex is still followed by a lookup buffer, an empty one.
                if skin.looked.is_none() && (coloured || tail.is_some()) {
                    c.skip(stripped::SIZE + 4)?;
                    vertices::array(&mut c, 4)?;
                }
                let colours = if coloured { vertices::colours(&mut c, vertices.count())? } else { &[][..] };
                Buffers { index, indices, vertices, colours, skin, level: Some(level), rest: tail.zip(c.take(c.left()).ok()).map(|(tail, rest)| (rest, tail)) }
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
            return Err(Refused::Malformed("a level's buffers"));
        }
        Ok(read)
    }
}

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
            c.skip(stripped::SIZE + 4)?;
            Some(vertices::array(c, 4)?.as_chunks().0)
        }
        false => None,
    };
    Ok((Skin { data, influences, looked, wide_bones, wide_weights }, vertices))
}
