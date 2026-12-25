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
