// SPDX-FileCopyrightText: 2016 Powzix, for ooz
// SPDX-FileCopyrightText: the authors of oozextract
// SPDX-FileCopyrightText: 2026 stringwright, changed
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::fetch::{byte, le16, le32, Bits};
use crate::rice::{self, Rice};
use crate::{check, Corrupt, Res};

// The most bits of a code. The table has a slot for each value of them.
const LONGEST: usize = 11;
const SLOTS: usize = 1 << LONGEST;
const MASK: u32 = SLOTS as u32 - 1;
// Where the symbols with codes of each length begin, and the room for all.
const BASE: [usize; LONGEST + 1] = [0x0, 0x0, 0x2, 0x6, 0xE, 0x1E, 0x3E, 0x7E, 0xFE, 0x1FE, 0x2FE, 0x3FE];
const ROOM: usize = 1280;

pub(crate) struct Lut([u16; SLOTS]);

pub(crate) fn decode(input: &[u8], src: usize, size: usize, dst: &mut [u8], kind: u8) -> Res<usize> {
    let end = src + size;
    let region = &input[..end];
    let mut bits = Bits::forward(region, src as isize);
    let mut syms = [0u8; ROOM];
    let mut prefix = BASE;
    let count = if !bits.bit() {
        old_lengths(&mut bits, &mut syms, &mut prefix)?
    } else if !bits.bit() {
        new_lengths(&mut bits, &mut syms, &mut prefix)?
    } else {
        return Err(Corrupt("Huffman stream's header"));
    };
    let at = bits.at();
    check(at >= src as isize && at <= end as isize, "Huffman stream's header")?;
    let at = at as usize;
    if count == 1 {
        dst.fill(syms[0]);
        return Ok(size);
    }
    let mut lut = Lut([0; SLOTS]);
    fill(&mut lut, &prefix, &syms)?;
    if kind == 1 {
        check(end - at >= 3, "Huffman stream's split")?;
        let mid = le16(input, at as isize) as usize;
        let from = at + 2;
        check(mid <= end - from, "Huffman stream's split")?;
        three(region, from, from + mid, end, dst, &lut)?;
    } else {
        check(end - at >= 6, "Huffman stream's split")?;
        let half = dst.len().div_ceil(2);
        let split = (le32(input, at as isize) & 0xFFFFFF) as usize;
        let from = at + 3;
        check(split <= end - from, "Huffman stream's split")?;
        let mid = from + split;
        let left = le16(input, from as isize) as usize;
        let from = from + 2;
        check(left + 2 <= end - from && end - mid >= 3, "Huffman stream's split")?;
        let right = le16(input, mid as isize) as usize;
        check(right + 2 <= end - (mid + 2), "Huffman stream's split")?;
        let (first, second) = dst.split_at_mut(half);
        three(&input[..mid], from, from + left, mid, first, &lut)?;
        three(region, mid + 2, mid + 2 + right, end, second, &lut)?;
    }
    Ok(size)
}

fn old_lengths(bits: &mut Bits, syms: &mut [u8; ROOM], prefix: &mut [usize; LONGEST + 1]) -> Res<i32> {
    let mut put = |len: i32, sym: u8| -> Res<()> {
        let len = len as usize;
        let slot = prefix[len];
        *syms.get_mut(slot).ok_or(Corrupt("Huffman code lengths"))? = sym;
        prefix[len] = slot + 1;
        Ok(())
    };
    if !bits.bit() {
        let count = bits.take(8);
        check(count != 0, "Huffman code lengths")?;
        if count == 1 {
            syms[0] = bits.take(8) as u8;
        } else {
            let width = bits.take(3);
            check(width <= 4, "Huffman code lengths")?;
            for _ in 0..count {
                bits.refill();
                let sym = bits.take(8) as u8;
                let len = bits.take(width) + 1;
                check(len <= LONGEST as i32, "Huffman code lengths")?;
                put(len, sym)?;
            }
        }
        return Ok(count);
    }
    let (mut sym, mut count, mut average) = (0i32, 0i32, 32i32);
    let forced = bits.take(2);
    let valid = 1u32 << (31 - (20 >> forced));
    bits.refill();
    let mut skip = bits.bit();
    while sym != 256 {
        if skip {
            skip = false;
        } else {
            check(bits.bits & 0xff000000 != 0, "Huffman code lengths")?;
            sym += bits.take(2 * (bits.zeros() + 1)) - 2 + 1;
            if sym >= 256 {
                break;
            }
        }
        bits.refill();
        check(bits.bits & 0xff000000 != 0, "Huffman code lengths")?;
        let mut n = bits.take(2 * (bits.zeros() + 1)) - 2 + 1;
        check(sym + n <= 256, "Huffman code lengths")?;
        bits.refill();
        count += n;
        loop {
            check(bits.bits >= valid, "Huffman code lengths")?;
            let lz = bits.zeros();
            let v = bits.take(lz + forced + 1) + ((lz - 1) << forced);
            let len = (-(v & 1) ^ (v >> 1)) + ((average + 2) >> 2);
            check((1..=LONGEST as i32).contains(&len), "Huffman code lengths")?;
            average = len + ((3 * average + 2) >> 2);
            bits.refill();
            put(len, sym as u8)?;
            sym += 1;
            n -= 1;
            if n == 0 {
                break;
            }
        }
    }
    check(sym == 256 && count >= 2, "Huffman code lengths")?;
    Ok(count)
}

fn new_lengths(bits: &mut Bits, syms: &mut [u8; ROOM], prefix: &mut [usize; LONGEST + 1]) -> Res<i32> {
    let forced = bits.take(2) as usize;
    let count = bits.take(8) + 1;
    let fluff = bits.fluff(count);
    let mut lens = [0u8; 512];
    let mut rice = Rice::after(bits);
    rice::lengths(bits.data, &mut lens[..count as usize + fluff], &mut rice)?;
    rice::low_bits(bits.data, &mut lens[..count as usize], forced, &mut rice)?;
    rice.resume(bits);
    let mut sum = 0x1e;
    for len in &mut lens[..count as usize] {
        let v = *len as i32;
        let v = (!(v & 1) + 1) ^ (v >> 1);
        let made = v + (sum >> 2) + 1;
        check((1..=LONGEST as i32).contains(&made), "Huffman code lengths")?;
        *len = made as u8;
        sum += v;
    }
    let ranges = rice::ranges(count, fluff, &lens, bits)?;
    let mut at = 0;
    for range in ranges.iter() {
        for (&len, sym) in lens[at..at + range.num as usize].iter().zip(range.symbol..) {
            let slot = prefix[len as usize];
            *syms.get_mut(slot).ok_or(Corrupt("Huffman code lengths"))? = sym as u8;
            prefix[len as usize] = slot + 1;
        }
        at += range.num as usize;
    }
    Ok(count)
}

fn fill(lut: &mut Lut, prefix: &[usize; LONGEST + 1], syms: &[u8; ROOM]) -> Res<()> {
    let (mut slot, mut size) = (0usize, 1usize);
    for len in 1..BASE.len() {
        lut.0.copy_within(0..size, size);
        size *= 2;
        let step = 1usize << (LONGEST - len);
        for &sym in &syms[BASE[len]..prefix[len]] {
            check(slot + step <= SLOTS, "Huffman code lengths")?;
            let at = ((slot as u16).reverse_bits() >> (16 - LONGEST)) as usize;
            lut.0[at] = u16::from_be_bytes([len as u8, sym]);
            slot += step;
        }
    }
    check(slot == SLOTS, "Huffman code lengths")
}

fn three(data: &[u8], src: usize, mid: usize, end: usize, dst: &mut [u8], lut: &Lut) -> Res<()> {
    check(src <= mid && mid <= end && end <= data.len(), "Huffman stream's split")?;
    let table = &lut.0;
    let (mut a, mut b, mut c) = (src as isize, mid as isize, end as isize);
    let (mut a_bits, mut b_bits, mut c_bits) = (0u32, 0u32, 0u32);
    let (mut a_pos, mut b_pos, mut c_pos) = (0i32, 0i32, 0i32);
    let mut d = 0usize;
    let stop = dst.len();
    if end - mid >= 8 && dst.len() >= 16 {
        let (mut a_wide, mut b_wide, mut c_wide) = (0u64, 0u64, 0u64);
        let last = dst.len() - 14;
        c -= 8;
        let from = data.as_ptr();
        while d < last && a <= b && b <= c {
            // SAFETY: `src <= a <= b <= c` and `c + 8 <= end <= data.len()` hold here, so each 8-byte read lies in
            // `data`.
            let words = unsafe { [word(from, a), word(from, b), word(from, c)] };
            a_wide |= u64::from_le_bytes(words[0]) << a_pos;
            a += ((63 - a_pos) >> 3) as isize;
            c_wide |= u64::from_be_bytes(words[2]) << c_pos;
            c -= ((63 - c_pos) >> 3) as isize;
            b_wide |= u64::from_le_bytes(words[1]) << b_pos;
            b += ((63 - b_pos) >> 3) as isize;
            a_pos |= 56;
            c_pos |= 56;
            b_pos |= 56;
            let mut out = [0u8; 15];
            for k in 0..5 {
                out[3 * k] = symbol(table, &mut a_wide, &mut a_pos);
                out[3 * k + 1] = symbol(table, &mut c_wide, &mut c_pos);
                out[3 * k + 2] = symbol(table, &mut b_wide, &mut b_pos);
            }
            dst[d..d + 15].copy_from_slice(&out);
            d += 15;
        }
        a -= (a_pos >> 3) as isize;
        a_pos &= 7;
        c += 8 + (c_pos >> 3) as isize;
        c_pos &= 7;
        b -= (b_pos >> 3) as isize;
        b_pos &= 7;
        (a_bits, b_bits, c_bits) = (a_wide as u32, b_wide as u32, c_wide as u32);
    }
    while d < stop {
        if b - a <= 1 {
            if b - a == 1 {
                a_bits |= (byte(data, a) as u32) << a_pos;
            }
        } else {
            a_bits |= le16(data, a) << a_pos;
        }
        let e = table[(a_bits & MASK) as usize];
        a_pos -= (e >> 8) as i32;
        a_bits >>= e >> 8;
        dst[d] = e as u8;
        d += 1;
        a += ((7 - a_pos) >> 3) as isize;
        a_pos &= 7;
        if d < stop {
            if c - b <= 1 {
                if c - b == 1 {
                    let m = byte(data, b) as u32;
                    c_bits |= m << c_pos;
                    b_bits |= m << b_pos;
                }
            } else {
                c_bits |= ((le16(data, c - 2) as u16).swap_bytes() as u32) << c_pos;
                b_bits |= le16(data, b) << b_pos;
            }
            let e = table[(c_bits & MASK) as usize];
            dst[d] = e as u8;
            d += 1;
            c_pos -= (e >> 8) as i32;
            c_bits >>= e >> 8;
            c -= ((7 - c_pos) >> 3) as isize;
            c_pos &= 7;
            if d < stop {
                let e = table[(b_bits & MASK) as usize];
                dst[d] = e as u8;
                d += 1;
                b_pos -= (e >> 8) as i32;
                b_bits >>= e >> 8;
                b += ((7 - b_pos) >> 3) as isize;
                b_pos &= 7;
            }
        }
        check(a <= b && b <= c, "Huffman stream")?;
    }
    check(a == mid as isize && c == b, "Huffman stream")
}

#[inline(always)]
unsafe fn word(from: *const u8, at: isize) -> [u8; 8] {
    std::ptr::read_unaligned(from.offset(at).cast::<[u8; 8]>())
}

#[inline(always)]
fn symbol(table: &[u16; SLOTS], bits: &mut u64, pos: &mut i32) -> u8 {
    let e = table[(*bits & u64::from(MASK)) as usize];
    *bits >>= e >> 8;
    *pos -= (e >> 8) as i32;
    e as u8
}
