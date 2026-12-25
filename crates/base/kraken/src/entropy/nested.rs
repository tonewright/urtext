// SPDX-FileCopyrightText: 2016 Powzix, for ooz
// SPDX-FileCopyrightText: the authors of oozextract
// SPDX-FileCopyrightText: 2026 stringwright, changed
// SPDX-License-Identifier: GPL-3.0-or-later

use super::{block_size, Head};
use crate::fetch::{be32, le16, le32};
use crate::{check, Corrupt, Res};

pub(crate) fn recursive(input: &[u8], src: usize, size: usize, dst: &mut [u8], scratch: &mut [u8], depth: u32) -> Res<usize> {
    check(size >= 6, "nested streams")?;
    let end = src + size;
    let head = input[src];
    let n = head & 0x7f;
    check(n >= 2, "nested streams")?;
    if head & 0x80 != 0 {
        let mut made = [0];
        let used = arrays(input, src, end, dst, &mut made, scratch, depth)?;
        check(made[0] == dst.len(), "nested streams")?;
        return Ok(used);
    }
    let (mut at, mut made) = (src + 1, 0);
    for _ in 0..n {
        let (used, count) = super::bytes(input, at, end, &mut dst[made..], scratch, depth)?;
        made += count;
        at += used;
    }
    check(made == dst.len(), "nested streams")?;
    Ok(at - src)
}

struct Varbits<'a> {
    data: &'a [u8],
    lenlog2: &'a [u8],
    f: isize,
    b: isize,
    f_bits: u32,
    b_bits: u32,
    f_pos: i32,
    b_pos: i32,
    taken: usize,
    pair: Option<u32>,
}

impl Varbits<'_> {
    fn next(&mut self, count: usize) -> Res<u32> {
        if let Some(v) = self.pair.take() {
            self.taken += 1;
            return Ok(v);
        }
        check(self.taken < count, "multi-array lengths")?;
        let i = self.taken;
        self.f_bits |= be32(self.data, self.f).wrapping_shr((24 - self.f_pos) as u32);
        let f_len = self.lenlog2[i] as u32;
        let v_f = if i + 1 < count {
            self.f += ((self.f_pos + 7) >> 3) as isize;
            self.b_bits |= le32(self.data, self.b - 4).wrapping_shr((24 - self.b_pos) as u32);
            self.b -= ((self.b_pos + 7) >> 3) as isize;
            let b_len = self.lenlog2[i + 1] as u32;
            self.f_bits = (self.f_bits | 1).rotate_left(f_len);
            self.f_pos += f_len as i32 - 8 * ((self.f_pos + 7) >> 3);
            self.b_bits = (self.b_bits | 1).rotate_left(b_len);
            self.b_pos += b_len as i32 - 8 * ((self.b_pos + 7) >> 3);
            let v_f = self.f_bits & mask(f_len);
            self.f_bits &= !mask(f_len);
            let v_b = self.b_bits & mask(b_len);
            self.b_bits &= !mask(b_len);
            self.pair = Some(v_b);
            v_f
        } else {
            self.f_bits = (self.f_bits | 1).rotate_left(f_len);
            self.f_bits & mask(f_len)
        };
        self.taken += 1;
        Ok(v_f)
    }
}

fn mask(n: u32) -> u32 {
    if n >= 31 {
        u32::MAX
    } else {
        (2u32 << n) - 1
    }
}

// Gathers as many streams as `into` holds into `dst`, one after another, their lengths put in `into`; the bytes read.
pub(crate) fn arrays(input: &[u8], src: usize, end: usize, dst: &mut [u8], into: &mut [usize], scratch: &mut [u8], depth: u32) -> Res<usize> {
    check(end - src >= 4, "multi-array")?;
    let files = (input[src] & 0x3f) as usize;
    check(input[src] & 0x80 != 0, "multi-array")?;
    let mut at = src + 1;
    if files == 0 {
        let mut made = 0;
        for len in into {
            let (used, size) = super::bytes(input, at, end, &mut dst[made..], scratch, depth)?;
            *len = size;
            made += size;
            at += used;
        }
        return Ok(at - src);
    }
    let mut spans = [(0usize, 0usize); 63];
    let mut total = 0;
    for span in spans.iter_mut().take(files) {
        let rest = &mut scratch[total..];
        let size = Head::read(input, at, end)?.size;
        check(size <= rest.len(), "multi-array")?;
        let (out, nested) = rest.split_at_mut(size);
        let (used, made) = super::bytes(input, at, end, out, nested, depth)?;
        *span = (total, made);
        total += made;
        at += used;
    }
    check(end - at >= 3, "multi-array")?;
    let q = le16(input, at as isize) as usize;
    at += 2;
    let indexes = block_size(input, at, end, total)?;
    check(indexes >= into.len() && scratch.len() >= total + 2 * indexes, "multi-array")?;
    let (arrays, rest) = scratch.split_at_mut(total);
    let (lenlog2, rest) = rest.split_at_mut(indexes);
    let (index, nested) = rest.split_at_mut(indexes);
    let lens = if q & 0x8000 != 0 {
        let (used, made) = super::bytes(input, at, end, index, nested, depth)?;
        check(made == indexes, "multi-array")?;
        at += used;
        for (t, l) in index.iter_mut().zip(lenlog2.iter_mut()) {
            *l = *t >> 4;
            *t &= 0xF;
        }
        indexes
    } else {
        let (used, made) = super::bytes(input, at, end, index, nested, depth)?;
        check(made == indexes, "multi-array")?;
        at += used;
        let chunk = indexes - into.len();
        let (used, made) = super::bytes(input, at, end, &mut lenlog2[..chunk], nested, depth)?;
        check(made == chunk, "multi-array")?;
        at += used;
        check(lenlog2[..chunk].iter().all(|&l| l <= 16), "multi-array")?;
        chunk
    };
    let complen = q & 0x3FFF;
    check(complen <= end - at, "multi-array")?;
    let actual = at + complen;
    let mut varbits = Varbits { data: input, lenlog2, f: at as isize, b: actual as isize, f_bits: 0, b_bits: 0, f_pos: 24, b_pos: 24, taken: 0, pair: None };
    let (mut index, mut made) = (index.iter(), 0usize);
    for size in into {
        let from = made;
        loop {
            let source = usize::from(*index.next().ok_or(Corrupt("multi-array"))?);
            if source == 0 {
                break;
            }
            check(source <= files, "multi-array")?;
            let len = varbits.next(lens)? as usize;
            let (from, left) = &mut spans[source - 1];
            check(len <= *left && len <= dst.len() - made, "multi-array")?;
            dst[made..made + len].copy_from_slice(&arrays[*from..*from + len]);
            *from += len;
            *left -= len;
            made += len;
        }
        if q & 0x8000 != 0 {
            varbits.next(lens)?;
        }
        *size = made - from;
    }
    check(varbits.taken == lens, "multi-array")?;
    check(spans[..files].iter().all(|&(_, left)| left == 0), "multi-array")?;
    Ok(actual - src)
}
