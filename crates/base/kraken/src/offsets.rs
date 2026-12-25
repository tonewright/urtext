// SPDX-FileCopyrightText: 2016 Powzix, for ooz
// SPDX-FileCopyrightText: the authors of oozextract
// SPDX-FileCopyrightText: 2026 stringwright, changed
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::fetch::Bits;
use crate::stream::{Reading, Stream};
use crate::{check, Corrupt, Res};

// How far back a chunk's matches lie, as its streams state it: a byte each and, where `scale` is neither 0 nor 1, another for
// what is over.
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

    // Puts each distance in `offs`, below zero, and each of `lengths` in `lens`, from the bits both leave over, which are the
    // rest of the chunk.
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
        ((w & m) << 4).wrapping_add((v & 0xF) as u32).wrapping_sub(248)
    } else {
        let n = v - 0xF0 + 4;
        let w = (bits.bits | 1).rotate_left(n as u32);
        bits.bitpos += n;
        let m = (2u32 << n) - 1;
        bits.bits = w & !m;
        let mut r = 8322816u32.wrapping_add((w & m) << 12);
        S::fill(bits);
        r = r.wrapping_add(bits.bits >> 20);
        bits.bitpos += 12;
        bits.bits <<= 12;
        r
    };
    S::fill(bits);
    rv as i32
}

fn wide<S: Side>(bits: &mut Bits, n: i32) -> i32 {
    let rv = if n <= 24 {
        bits.take(n)
    } else {
        let high = bits.take(24) << (n - 24);
        S::fill(bits);
        high.wrapping_add(bits.take(n - 24))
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
            let cmd = pair[0] as i32;
            check(cmd >> 3 <= 26, "LZ offsets")?;
            let o = ((8 + (cmd & 7)) << (cmd >> 3)) | wide::<Ahead>(&mut a, cmd >> 3);
            offs.push(8 - o);
            if let Some(&v) = pair.get(1) {
                let cmd = v as i32;
                check(cmd >> 3 <= 26, "LZ offsets")?;
                let o = ((8 + (cmd & 7)) << (cmd >> 3)) | wide::<Behind>(&mut b, cmd >> 3);
                offs.push(8 - o);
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
    a.p -= ((24 - a.bitpos) >> 3) as isize;
    b.p += ((24 - b.bitpos) >> 3) as isize;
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
        lens.push(v.wrapping_add(3) as i32);
    }
    check(next == long_count, "LZ lengths")
}
