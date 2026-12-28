// SPDX-FileCopyrightText: 2016 Powzix, for ooz
// SPDX-FileCopyrightText: the authors of oozextract
// SPDX-FileCopyrightText: 2026 stringwright, changed
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::fetch::{Bits, FILLED};
use crate::stream::{Reading, Stream};
use crate::{check, Corrupt, Res};

// A length is this much more than what is stated.
pub(crate) const STATED_FROM: usize = 3;
// The least distance. The high bits of one are at least 16, above four low bits, or twelve in the long form.
const NEAREST: u32 = 8;
const LEAST_HIGH: u32 = 16;
const NEAR_BIAS: u32 = (LEAST_HIGH << 4) - NEAREST;
// The long form begins about where the short one ends.
const FAR_BASE: u32 = (1 << 23) - 256 - (LEAST_HIGH << 12);

// The distances of a chunk's matches: a stream of one byte each and, if `scale` is neither 0 nor 1, a second stream
// with the remainders.
pub(crate) struct Distances {
    offsets: Stream,
    extra: Option<Stream>,
    scale: i32,
}

impl Distances {
    pub(crate) fn read(reading: &mut Reading, bound: usize) -> Res<Distances> {
        if reading.peek()? & 0x80 == 0 {
            return Ok(Distances { offsets: reading.stream(bound)?, extra: None, scale: 0 });
        }
        let scale = i32::from(reading.take(1)?[0]) - 127;
        let offsets = reading.stream(bound)?;
        let extra = if scale == 1 { None } else { Some(reading.stream(offsets.len)?) };
        check(extra.is_none_or(|extra| extra.len == offsets.len), "LZ offsets")?;
        Ok(Distances { offsets, extra, scale })
    }

    // Distances are written to `offs` as negative numbers. The extra bits of the distances and lengths are the rest of
    // the chunk.
    pub(crate) fn unpack(&self, reading: &Reading, lengths: Stream, offs: &mut Vec<i32>, lens: &mut Vec<i32>) -> Res<()> {
        let (input, scratch) = (reading.input, &*reading.scratch);
        let packed = Packed { offsets: self.offsets.bytes(input, scratch), extra: self.extra.map(|extra| extra.bytes(input, scratch)), scale: self.scale, lengths: lengths.bytes(input, scratch) };
        unpack(input, reading.src, reading.end, &packed, offs, lens)
    }
}

struct Packed<'a> {
    offsets: &'a [u8],
    extra: Option<&'a [u8]>,
    scale: i32,
    lengths: &'a [u8],
}

trait Side {
    fn fill(bits: &mut Bits);
}

struct Ahead;
struct Behind;

impl Side for Ahead {
    fn fill(bits: &mut Bits) {
        bits.refill();
    }
}

impl Side for Behind {
    fn fill(bits: &mut Bits) {
        bits.refill_back();
    }
}

fn distance<S: Side>(bits: &mut Bits, v: i32) -> i32 {
    let rv = if v < 0xF0 {
        let n = (v >> 4) + 4;
        let w = (bits.bits | 1).rotate_left(n as u32);
        bits.bitpos += n;
        let m = (2u32 << n) - 1;
        bits.bits = w & !m;
        ((w & m) << 4).wrapping_add((v & 0xF) as u32).wrapping_sub(NEAR_BIAS)
    } else {
        let n = v - 0xF0 + 4;
        let w = (bits.bits | 1).rotate_left(n as u32);
        bits.bitpos += n;
        let m = (2u32 << n) - 1;
        bits.bits = w & !m;
        let mut r = FAR_BASE.wrapping_add((w & m) << 12);
        S::fill(bits);
        r = r.wrapping_add(bits.bits >> 20);
        bits.bitpos += 12;
        bits.bits <<= 12;
        r
    };
    S::fill(bits);
    rv as i32
}

fn scaled<S: Side>(bits: &mut Bits, v: i32) -> Res<i32> {
    check(v >> 3 <= 26, "LZ offsets")?;
    Ok(((8 + (v & 7)) << (v >> 3)) | wide::<S>(bits, v >> 3))
}

fn wide<S: Side>(bits: &mut Bits, n: i32) -> i32 {
    let rv = if n <= FILLED {
        bits.take(n)
    } else {
        let high = bits.take(FILLED) << (n - FILLED);
        S::fill(bits);
        high.wrapping_add(bits.take(n - FILLED))
    };
    S::fill(bits);
    rv
}

fn length<S: Side>(bits: &mut Bits) -> Res<i32> {
    let mut n = bits.zeros();
    check(n <= 12, "LZ lengths")?;
    bits.bitpos += n;
    bits.bits <<= n;
    S::fill(bits);
    n += 7;
    bits.bitpos += n;
    let rv = (bits.bits >> (32 - n)) as i32 - 64;
    bits.bits <<= n;
    S::fill(bits);
    Ok(rv)
}

fn unpack(input: &[u8], src: usize, end: usize, packed: &Packed, offs: &mut Vec<i32>, lens: &mut Vec<i32>) -> Res<()> {
    let region = &input[src..end];
    let mut a = Bits::forward(region, 0);
    let mut b = Bits::backward(region, region.len() as isize);
    check(b.bits >= 0x2000, "LZ offsets")?;
    let mut n = b.zeros();
    b.bitpos += n;
    b.bits <<= n;
    b.refill_back();
    n += 1;
    let long_count = ((b.bits >> (32 - n)) - 1) as usize;
    b.bitpos += n;
    b.bits <<= n;
    b.refill_back();

    offs.clear();
    if packed.scale == 0 {
        for pair in packed.offsets.chunks(2) {
            offs.push(-distance::<Ahead>(&mut a, pair[0] as i32));
            if let Some(&v) = pair.get(1) {
                offs.push(-distance::<Behind>(&mut b, v as i32));
            }
        }
    } else {
        for pair in packed.offsets.chunks(2) {
            offs.push(8 - scaled::<Ahead>(&mut a, pair[0] as i32)?);
            if let Some(&v) = pair.get(1) {
                offs.push(8 - scaled::<Behind>(&mut b, v as i32)?);
            }
        }
        if packed.scale != 1 {
            let extra = packed.extra.ok_or(Corrupt("LZ offsets"))?;
            check(extra.len() >= offs.len(), "LZ offsets")?;
            for (o, &low) in offs.iter_mut().zip(extra) {
                *o = o.wrapping_mul(packed.scale).wrapping_sub(low as i32);
            }
        }
    }

    check(long_count <= 512, "LZ lengths")?;
    let mut long = [0u32; 512];
    for (i, slot) in long[..long_count].iter_mut().enumerate() {
        *slot = if i % 2 == 0 { length::<Ahead>(&mut a)? } else { length::<Behind>(&mut b)? } as u32;
    }
    a.p -= ((FILLED - a.bitpos) >> 3) as isize;
    b.p += ((FILLED - b.bitpos) >> 3) as isize;
    check(a.p == b.p, "LZ offsets")?;

    lens.clear();
    let mut next = 0;
    for &v in packed.lengths {
        let mut v = v as u32;
        if v == 255 {
            check(next < long_count, "LZ lengths")?;
            v = long[next].wrapping_add(255);
            next += 1;
        }
        lens.push(v.wrapping_add(STATED_FROM as u32) as i32);
    }
    check(next == long_count, "LZ lengths")
}
