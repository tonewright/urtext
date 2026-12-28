// SPDX-FileCopyrightText: 2016 Powzix, for ooz
// SPDX-FileCopyrightText: the authors of oozextract
// SPDX-FileCopyrightText: 2026 stringwright, changed
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::fetch::{be24, be32};
use crate::{check, huffman, tans, Corrupt, Res};

mod nested;
mod rle;

pub(crate) use nested::arrays;

// A damaged block could nest streams until the stack ends. No file tried nests as many.
const DEEPEST: u32 = 16;

pub(crate) struct Head {
    pub(crate) kind: u8,
    pub(crate) len: usize,
    pub(crate) src: usize,
    pub(crate) size: usize,
}

impl Head {
    pub(crate) fn read(input: &[u8], src: usize, end: usize) -> Res<Head> {
        check(end >= src + 2 && end <= input.len(), "stream header")?;
        let b0 = input[src];
        let kind = (b0 >> 4) & 7;
        let at = src as isize;
        if kind == 0 {
            let (len, size) = if b0 >= 0x80 {
                (2, u16::from_be_bytes([b0, input[src + 1]]) as usize & 0xFFF)
            } else {
                check(end - src >= 3, "stream header")?;
                let size = be24(input, at) as usize;
                check(size & !0x3FFFF == 0, "stream header")?;
                (3, size)
            };
            check(size <= end - src - len, "stream's size")?;
            return Ok(Head { kind, len, src: size, size });
        }
        let (len, packed, size) = if b0 >= 0x80 {
            check(end - src >= 3, "stream header")?;
            let bits = be24(input, at) as usize;
            let packed = bits & 0x3FF;
            (3, packed, packed + ((bits >> 10) & 0x3FF) + 1)
        } else {
            check(end - src >= 5, "stream header")?;
            let bits = be32(input, at + 1) as usize;
            let packed = bits & 0x3FFFF;
            let size = (((bits >> 18) | ((b0 as usize) << 14)) & 0x3FFFF) + 1;
            check(packed < size, "stream header")?;
            (5, packed, size)
        };
        check(packed <= end - src - len, "stream's size")?;
        Ok(Head { kind, len, src: packed, size })
    }

    pub(crate) fn stored(&self) -> bool {
        self.kind == 0
    }
}

pub(crate) fn bytes(input: &[u8], src: usize, end: usize, dst: &mut [u8], scratch: &mut [u8], depth: u32) -> Res<(usize, usize)> {
    let head = Head::read(input, src, end)?;
    check(head.size <= dst.len(), "stream's size")?;
    let from = src + head.len;
    let dst = &mut dst[..head.size];
    if head.stored() {
        dst.copy_from_slice(&input[from..from + head.src]);
        return Ok((head.len + head.src, head.size));
    }
    check(depth < DEEPEST, "stream's nesting")?;
    let used = match head.kind {
        2 | 4 => huffman::decode(input, from, head.src, dst, head.kind >> 1)?,
        5 => nested::recursive(input, from, head.src, dst, scratch, depth + 1)?,
        3 => rle::decode(input, from, head.src, dst, scratch, depth + 1)?,
        1 => tans::decode(input, from, head.src, dst)?,
        _ => return Err(Corrupt("stream's kind")),
    };
    check(used == head.src, "stream's size")?;
    Ok((head.len + head.src, head.size))
}

pub(crate) fn block_size(input: &[u8], src: usize, end: usize, capacity: usize) -> Res<usize> {
    let head = Head::read(input, src, end)?;
    check(head.kind < 6, "stream's kind")?;
    check(head.size <= capacity, "stream's size")?;
    Ok(head.size)
}
