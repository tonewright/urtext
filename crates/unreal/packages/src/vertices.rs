// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::stripped;
use urtext_cursor::{Cursor, Refused};

const POSITION: usize = 12;

// Where a mesh's vertices are, how they face and where they lie on its textures, as every kind of mesh writes them.
#[derive(Debug, Default)]
pub(crate) struct Vertices<'a> {
    pub(crate) positions: &'a [u8],
    pub(crate) tangents: &'a [u8],
    // Whether each vector of the above takes eight bytes rather than four.
    pub(crate) fine: bool,
    pub(crate) coordinates: &'a [u8],
    pub(crate) channels: u32,
    // Whether each pair of the above is of floats rather than halves.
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

    /// The tangent of vertex `n / 2` or, where `n` is odd, its normal, as the graphics card makes numbers of the bytes.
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
                [half([a, b]), half([c, d])]
            }
        })
    }
}

pub(crate) fn half(bytes: [u8; 2]) -> f32 {
    let half = u32::from(u16::from_le_bytes(bytes));
    let (sign, exponent, fraction) = ((half & 0x8000) << 16, half >> 10 & 0x1f, half & 0x3ff);
    f32::from_bits(sign | match exponent {
        // Too small for its exponent: so many of the smallest there is.
        0 => (fraction as f32 * 2f32.powi(-24)).to_bits(),
        31 => 0x7f80_0000 | fraction << 13,
        _ => (exponent + 127 - 15) << 23 | fraction << 13,
    })
}

pub(crate) fn read<'a>(c: &mut Cursor<'a>) -> Result<Vertices<'a>, Refused> {
    let refused = Refused::Layout("a level's vertices");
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
    // The engine may write one vertex more where the channels are odd in number.
    let vertex = (channels as usize).checked_mul(pair).ok_or(refused.clone())?;
    let (coordinates, more) = vertex.checked_mul(count).and_then(|drawn| coordinates.split_at_checked(drawn)).ok_or(refused.clone())?;
    if tangents.len() / if fine { 16 } else { 8 } != count || !(more.is_empty() || channels % 2 == 1 && more.len() == vertex) {
        return Err(refused);
    }
    Ok(Vertices { positions, tangents, fine, coordinates, channels, whole })
}

/// The colours of so many vertices, four bytes each, blue first; empty where they have none.
pub(crate) fn colours<'a>(c: &mut Cursor<'a>, vertices: usize) -> Result<&'a [u8], Refused> {
    let stripped = stripped::read(c)?.rendering;
    c.skip(4)?;
    if c.u32()? == 0 || stripped {
        return Ok(&[]);
    }
    let colours = array(c, 4)?;
    if colours.len() / 4 == vertices { Ok(colours) } else { Err(Refused::Layout("a level's colours")) }
}

/// The bytes of one index, and the indices, as a static mesh writes them.
pub(crate) fn indices<'a>(c: &mut Cursor<'a>) -> Result<(u8, &'a [u8]), Refused> {
    let index = if c.bool()? { 4 } else { 2 };
    let indices = array(c, 1)?;
    c.skip(4)?;
    if indices.len() % usize::from(index) != 0 {
        return Err(Refused::Layout("a level's indices"));
    }
    Ok((index, indices))
}

/// The bytes of an array written with its element's size, which is `size` where that is not zero.
pub(crate) fn array<'a>(c: &mut Cursor<'a>, size: usize) -> Result<&'a [u8], Refused> {
    let stated = usize::try_from(c.i32()?).map_err(|_| Refused::Layout("an element's size"))?;
    if size != 0 && stated != size {
        return Err(Refused::Layout("an element's size"));
    }
    let n = c.count()?;
    c.take(n.checked_mul(stated).ok_or(Refused::Short)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_half_is_the_float_it_stands_for() {
        let read = [0x3c00u16, 0xc000, 0x3555, 0x7bff, 0x0001, 0x83ff, 0x7c00].map(|bits| half(bits.to_le_bytes()));
        assert_eq!(read, [1.0, -2.0, 0.333_251_95, 65504.0, 5.960_464_5e-8, -6.097_555e-5, f32::INFINITY]);
        assert!(half([1, 0x7e]).is_nan() && half([0, 0x80]).is_sign_negative());
    }
}
