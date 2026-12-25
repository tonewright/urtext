// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::mesh::{Lod, Section};
use crate::Payloads;
use urtext_cursor::{Cursor, Refused};

const MOST_INFLUENCES: usize = 12;

/// A bone moving a vertex.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
    positions: &'a [u8],
    skin: Skin<'a>,
}

// The bones moving each vertex and their weights: all of a vertex's bones, then its weights.
#[derive(Debug)]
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
    /// The bytes of one index, 2 or 4.
    pub fn index(&self) -> u8 {
        self.index
    }

    /// Its indices.
    pub fn indices(&self) -> &'a [u8] {
        self.indices
    }

    /// Its positions, three floats a vertex.
    pub fn positions(&self) -> &'a [u8] {
        self.positions
    }

    /// How many vertices it holds.
    pub fn vertices(&self) -> u32 {
        (self.positions.len() / 12) as u32
    }

    /// The bones moving vertex `vertex` of `section`, those of no weight left out; none where the vertex is not in its
    /// buffers.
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
    /// Its buffers, read from `payloads`; none where the file they lie in is not there, refused where a section's
    /// vertices lie past them.
    pub fn buffers<'p>(&self, payloads: &Payloads<'p>) -> Result<Option<Buffers<'p>>, Refused> {
        let Some(bytes) = payloads.at(self.buffers)? else { return Ok(None) };
        let mut c = Cursor::new(bytes);
        c.skip(2)?;
        let index = c.u8()?;
        let indices = array(&mut c, usize::from(index))?;
        c.skip(4 + 4)?;
        let positions = array(&mut c, 12)?;
        c.skip(2)?;
        let channels = c.u32()?;
        c.skip(4 + 4 + 4)?;
        array(&mut c, 0)?;
        array(&mut c, 0)?;
        c.skip(2)?;
        let (skin, skinned) = skin(&mut c, self.finer)?;
        let vertices = positions.len() / 12;
        let within = self.sections.iter().all(|s| s.base_vertex.checked_add(s.vertices).is_some_and(|end| end as usize <= vertices));
        if skinned as usize != vertices || !skin.fits(vertices) || !within || channels == 0 || !matches!(index, 2 | 4) {
            return Err(Refused::Layout("a level's buffers"));
        }
        Ok(Some(Buffers { index, indices, positions, skin }))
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
    let data = array(c, 1)?;
    let looked = match varying {
        true => {
            c.skip(2 + 4)?;
            Some(array(c, 4)?.as_chunks().0)
        }
        false => None,
    };
    Ok((Skin { data, influences, looked, wide_bones, wide_weights }, vertices))
}

fn array<'a>(c: &mut Cursor<'a>, size: usize) -> Result<&'a [u8], Refused> {
    let stated = usize::try_from(c.i32()?).map_err(|_| Refused::Layout("an element's size"))?;
    if size != 0 && stated != size {
        return Err(Refused::Layout("an element's size"));
    }
    let n = c.count()?;
    c.take(n.checked_mul(stated).ok_or(Refused::Short)?)
}
