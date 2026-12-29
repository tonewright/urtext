// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::stripped;
use urtext_cursor::{half, Cursor, Refused};
use urtext_fields::Fields;

const POSITION: usize = 12;

// The size of what a streamed level states of its texture coordinates, positions and colours: element sizes, counts and flags.
pub(crate) const DESCRIBED: usize = 4 * 4 + 2 * 4 + 2 * 4;

#[derive(Debug, Default)]
pub(crate) struct Vertices<'a> {
    pub(crate) positions: &'a [u8],
    pub(crate) tangents: &'a [u8],
    // Whether a tangent or normal takes eight bytes rather than four.
    pub(crate) fine: bool,
    pub(crate) coordinates: &'a [u8],
    pub(crate) channels: u32,
    // Whether a coordinate is two floats rather than two halves.
    pub(crate) whole: bool,
}

impl Vertices<'_> {
    pub(crate) fn count(&self) -> usize {
        self.positions.len() / POSITION
    }

    pub(crate) fn position(&self, n: usize) -> Option<[f32; 3]> {
        let at = self.positions.as_chunks::<POSITION>().0.get(n)?;
        Some([0, 4, 8].map(|k| f32::from_le_bytes([at[k], at[k + 1], at[k + 2], at[k + 3]])))
    }

    // Tangents and normals alternate: `2 * n` is the tangent of vertex `n`, and `2 * n + 1` its normal.
    pub(crate) fn vector(&self, n: usize) -> Option<[f32; 4]> {
        Some(match self.fine {
            true => {
                let held = self.tangents.as_chunks::<8>().0.get(n)?;
                [0, 2, 4, 6].map(|k| (f32::from(i16::from_le_bytes([held[k], held[k + 1]])) / 32767.0).max(-1.0))
            }
            false => self.tangents.as_chunks::<4>().0.get(n)?.map(|byte| (f32::from(byte as i8) / 127.0).max(-1.0)),
        })
    }

    pub(crate) fn uv(&self, n: usize, channel: u32) -> Option<[f32; 2]> {
        if channel >= self.channels {
            return None;
        }
        let at = n.checked_mul(self.channels as usize)?.checked_add(channel as usize)?;
        Some(match self.whole {
            true => {
                let &[a, b, c, d, e, f, g, h] = self.coordinates.as_chunks().0.get(at)?;
                [f32::from_le_bytes([a, b, c, d]), f32::from_le_bytes([e, f, g, h])]
            }
            false => {
                let &[a, b, c, d] = self.coordinates.as_chunks().0.get(at)?;
                [half(u16::from_le_bytes([a, b])), half(u16::from_le_bytes([c, d]))]
            }
        })
    }
}

pub(crate) fn read<'a>(c: &mut Cursor<'a>) -> Result<Vertices<'a>, Refused> {
    let refused = Refused::Malformed("a level's vertices");
    c.skip(4 + 4)?;
    let positions = array(c, POSITION)?;
    let stripped = stripped::read(c)?.rendering;
    let (channels, count) = (c.u32()?, c.u32()? as usize);
    let (whole, fine) = (c.bool()?, c.bool()?);
    if stripped || positions.len() / POSITION != count {
        return Err(refused);
    }
    let tangents = array(c, if fine { 16 } else { 8 })?;
    let pair = if whole { 8 } else { 4 };
    let coordinates = array(c, pair)?;
    // The engine may write one more vertex if the number of channels is odd.
    let vertex = (channels as usize).checked_mul(pair).ok_or(refused.clone())?;
    let (coordinates, more) = vertex.checked_mul(count).and_then(|drawn| coordinates.split_at_checked(drawn)).ok_or(refused.clone())?;
    if tangents.len() / if fine { 16 } else { 8 } != count || !(more.is_empty() || channels % 2 == 1 && more.len() == vertex) {
        return Err(refused);
    }
    Ok(Vertices { positions, tangents, fine, coordinates, channels, whole })
}

pub(crate) fn colours<'a>(c: &mut Cursor<'a>, vertices: usize) -> Result<&'a [u8], Refused> {
    let stripped = stripped::read(c)?.rendering;
    c.skip(4)?;
    if c.u32()? == 0 || stripped {
        return Ok(&[]);
    }
    let colours = array(c, 4)?;
    if colours.len() / 4 == vertices { Ok(colours) } else { Err(Refused::Malformed("a level's colours")) }
}

pub(crate) fn indices<'a>(c: &mut Cursor<'a>) -> Result<(u8, &'a [u8]), Refused> {
    let index = if c.bool()? { 4 } else { 2 };
    let indices = array(c, 1)?;
    c.skip(4)?;
    if indices.len() % usize::from(index) != 0 {
        return Err(Refused::Malformed("a level's indices"));
    }
    Ok((index, indices))
}

// `size` is the element size to expect, or 0 for any.
pub(crate) fn array<'a>(c: &mut Cursor<'a>, size: usize) -> Result<&'a [u8], Refused> {
    let stated = usize::try_from(c.i32()?).map_err(|_| Refused::Malformed("an element's size"))?;
    if size != 0 && stated != size {
        return Err(Refused::Malformed("an element's size"));
    }
    Ok(c.elements(stated)?.1)
}
