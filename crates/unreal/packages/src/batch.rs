// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::borrow::Cow;
use urtext_cursor::{Cursor, Refused};
use urtext_fields::Fields;

const WIDE: u16 = 0x8000;
const HASHED: usize = 8;

// Unreal 5's name batch: count, text size, hash algorithm, hashes, big-endian lengths (top bit: UTF-16), text.
pub(crate) fn batch<'a>(c: &mut Cursor<'a>) -> Result<Vec<Cow<'a, str>>, Refused> {
    let count = c.u32()? as usize;
    if count == 0 {
        return Ok(Vec::new());
    }
    c.skip(4 + 8)?;
    c.skip(count.checked_mul(HASHED).ok_or(Refused::Short)?)?;
    let lengths = c.take(count.checked_mul(2).ok_or(Refused::Short)?)?;
    lengths.as_chunks().0.iter().map(|length| c.text(u16::from_be_bytes(*length) & !WIDE, u16::from_be_bytes(*length) & WIDE != 0)).collect()
}

// An Unreal 4 container's names: each a big-endian length, then the text, which starts on an even byte if it is UTF-16.
pub(crate) fn run(bytes: &[u8]) -> Result<Vec<Cow<'_, str>>, Refused> {
    let (mut c, mut names) = (Cursor::new(bytes), Vec::new());
    while c.left() > 0 {
        let length = c.u16()?.swap_bytes();
        let wide = length & WIDE != 0;
        c.skip(usize::from(wide) & c.at())?;
        names.push(c.text(length & !WIDE, wide)?);
    }
    Ok(names)
}
