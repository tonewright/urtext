// SPDX-FileCopyrightText: 2016 Powzix, for ooz
// SPDX-FileCopyrightText: the authors of oozextract
// SPDX-FileCopyrightText: 2026 stringwright, changed
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::fetch::{be32, le32, Bits};
use crate::rice::{self, Rice};
use crate::{check, Corrupt, Res};

#[derive(Default, Clone, Copy)]
struct Ent {
    x: u32,
    bits: u8,
    symbol: u8,
    w: u16,
}

struct Table {
    a_used: usize,
    b_used: usize,
    a: [u8; 256],
    b: [u32; 256],
}

struct Side<'a> {
    data: &'a [u8],
    p: isize,
    bits: u64,
    pos: i32,
}

impl Side<'_> {
    fn forward(&mut self) {
        self.bits |= (le32(self.data, self.p) as u64) << self.pos;
        self.p += ((31 - self.pos) >> 3) as isize;
        self.pos |= 24;
    }

    fn backward(&mut self) {
        self.bits |= (be32(self.data, self.p - 4) as u64) << self.pos;
        self.p -= ((31 - self.pos) >> 3) as isize;
        self.pos |= 24;
    }

    fn round(&mut self, lut: &[Ent; 2048], state: &mut usize) -> u8 {
        let e = lut[*state & 2047];
        self.pos -= e.bits as i32;
        *state = (self.bits & e.x as u64) as usize + e.w as usize;
        self.bits >>= e.bits;
        e.symbol
    }
}

pub(crate) fn decode(input: &[u8], src: usize, size: usize, dst: &mut [u8]) -> Res<usize> {
    check(size >= 8 && dst.len() >= 5, "tANS stream")?;
    let end = src + size;
    let region = &input[..end];
    let mut br = Bits::forward(region, src as isize);
    check(!br.bit(), "tANS stream's header")?;
    let l_bits = br.take(2) + 8;
    let table = read_table(&mut br, l_bits)?;
    let at = br.at();
    check(at < end as isize, "tANS stream's header")?;
    let mut lut = [Ent::default(); 2048];
    fill(&mut lut, &table, l_bits)?;
    let mask = (1u64 << l_bits) - 1;
    let mut f = Side { data: input, p: at + 4, bits: le32(input, at) as u64, pos: 32 };
    let back = end as isize - 4;
    let mut b = Side { data: input, p: back, bits: be32(input, back) as u64, pos: 32 };
    let mut state = [0usize; 5];
    for k in 0..2 {
        state[2 * k] = (f.bits & mask) as usize;
        state[2 * k + 1] = (b.bits & mask) as usize;
        f.bits >>= l_bits;
        f.pos -= l_bits;
        b.bits >>= l_bits;
        b.pos -= l_bits;
    }
    f.forward();
    state[4] = (f.bits & mask) as usize;
    f.bits >>= l_bits;
    f.pos -= l_bits;
    f.p -= (f.pos >> 3) as isize;
    f.pos &= 7;
    b.p = back + (b.pos >> 3) as isize;
    b.pos &= 7;

    let stop = dst.len() - 5;
    let mut d = 0;
    while d + 10 <= stop {
        let out: &mut [u8; 10] = (&mut dst[d..d + 10]).try_into().map_err(|_| Corrupt("tANS stream"))?;
        f.forward();
        out[0] = f.round(&lut, &mut state[0]);
        out[1] = f.round(&lut, &mut state[1]);
        f.forward();
        out[2] = f.round(&lut, &mut state[2]);
        out[3] = f.round(&lut, &mut state[3]);
        f.forward();
        out[4] = f.round(&lut, &mut state[4]);
        b.backward();
        out[5] = b.round(&lut, &mut state[0]);
        out[6] = b.round(&lut, &mut state[1]);
        b.backward();
        out[7] = b.round(&lut, &mut state[2]);
        out[8] = b.round(&lut, &mut state[3]);
        b.backward();
        out[9] = b.round(&lut, &mut state[4]);
        d += 10;
    }
    let mut step = 0;
    while d < stop {
        dst[d] = if step < 5 {
            if step & 1 == 0 {
                f.forward();
            }
            f.round(&lut, &mut state[step])
        } else {
            if step & 1 == 1 {
                b.backward();
            }
            b.round(&lut, &mut state[step - 5])
        };
        d += 1;
        step += 1;
    }
    check(b.p + (f.pos >> 3) as isize + (b.pos >> 3) as isize == f.p, "tANS stream")?;
    check(state.iter().all(|&s| s < 256), "tANS stream")?;
    for (k, &s) in state.iter().enumerate() {
        dst[stop + k] = s as u8;
    }
    Ok(size)
}

fn read_table(bits: &mut Bits, l_bits: i32) -> Res<Table> {
    let mut t = Table { a_used: 0, b_used: 0, a: [0; 256], b: [0; 256] };
    let l = 1 << l_bits;
    bits.refill();
    match bits.bit() {
        true => rice_table(bits, l, &mut t)?,
        false => listed_table(bits, l_bits, &mut t)?,
    }
    Ok(t)
}

// The weights of a table as differences from their average, whose lengths are in a Rice code.
fn rice_table(bits: &mut Bits, l: i32, t: &mut Table) -> Res<()> {
    let q = bits.take(3);
    let count = bits.take(8) + 1;
    check(count >= 2, "tANS table")?;
    let fluff = bits.fluff(count);
    let mut lens = [0u8; 512 + 16];
    let mut r = Rice::after(bits);
    rice::lengths(bits.data, &mut lens[..count as usize + fluff], &mut r)?;
    r.resume(bits);
    let ranges = rice::ranges(count, fluff, &lens, bits)?;
    bits.refill();
    let (mut at, mut average, mut sum) = (0usize, 6i32, 0i32);
    for range in ranges.iter() {
        for symbol in (range.symbol as i32..).take(range.num as usize) {
            bits.refill();
            let extra = lens[at] as i32 + q;
            at += 1;
            check(extra <= 15, "tANS table")?;
            let mut v = bits.take(extra) + (1 << extra) - (1 << q);
            let quarter = average >> 2;
            let mut limit = 2 * quarter;
            if v <= limit {
                v = quarter + (((v as u32) >> 1) as i32 ^ -(v & 1));
            }
            limit = limit.min(v);
            v += 1;
            average += limit - quarter;
            *t.a.get_mut(t.a_used).ok_or(Corrupt("tANS table"))? = symbol as u8;
            *t.b.get_mut(t.b_used).ok_or(Corrupt("tANS table"))? = ((symbol << 16) + v) as u32;
            if v == 1 {
                t.a_used += 1;
            }
            if v >= 2 {
                t.b_used += 1;
            }
            sum += v;
        }
    }
    check(sum == l, "tANS table")
}

// The weights of a table of a few symbols, listed from the least up. The last symbol has what is left.
fn listed_table(bits: &mut Bits, l_bits: i32, t: &mut Table) -> Res<()> {
    let l = 1 << l_bits;
    let mut seen = [false; 256];
    let count = bits.take(3) + 1;
    let width = l_bits.ilog2() as i32 + 1;
    let delta_bits = bits.take(width);
    check(delta_bits != 0 && delta_bits <= l_bits, "tANS table")?;
    let (mut weight, mut total) = (0, 0);
    for _ in 0..count {
        bits.refill();
        let sym = bits.take(8);
        check(!seen[sym as usize], "tANS table")?;
        weight += bits.take(delta_bits);
        check(weight != 0, "tANS table")?;
        seen[sym as usize] = true;
        if weight == 1 {
            t.a[t.a_used] = sym as u8;
            t.a_used += 1;
        } else {
            t.b[t.b_used] = ((sym << 16) + weight) as u32;
            t.b_used += 1;
        }
        total += weight;
    }
    bits.refill();
    let sym = bits.take(8);
    check(!seen[sym as usize] && l - total >= weight && l - total > 1, "tANS table")?;
    t.b[t.b_used] = ((sym << 16) + (l - total)) as u32;
    t.b_used += 1;
    t.a[..t.a_used].sort_unstable();
    t.b[..t.b_used].sort_unstable();
    Ok(())
}

fn fill(lut: &mut [Ent; 2048], t: &Table, l_bits: i32) -> Res<()> {
    let len = 1usize << l_bits;
    check(t.a_used <= len, "tANS table")?;
    let left = len - t.a_used;
    let (sa, rest) = (left >> 2, left & 3);
    let mut pointers = [0usize; 4];
    let mut sb = 0;
    for (j, slot) in pointers.iter_mut().enumerate().skip(1) {
        sb += sa + usize::from(rest > j - 1);
        *slot = sb;
    }
    for (i, &symbol) in t.a[..t.a_used].iter().enumerate() {
        lut[left + i] = Ent { w: 0, bits: l_bits as u8, x: (1 << l_bits) - 1, symbol };
    }
    let mut put = |at: &mut usize, e: Ent| -> Res<()> {
        check(*at < len, "tANS table")?;
        lut[*at] = e;
        *at += 1;
        Ok(())
    };
    let l = len as i32;
    let mut sum = 0i32;
    for &entry in &t.b[..t.b_used] {
        let weight = (entry & 0xffff) as i32;
        let symbol = (entry >> 16) as u8;
        check(weight > 0 && weight < l, "tANS table")?;
        if weight > 4 {
            let sym_bits = weight.ilog2() as i32;
            let mut z = l_bits - sym_bits;
            let mut e = Ent { symbol, bits: z as u8, x: (1 << z) - 1, w: ((l - 1) & (weight << z)) as u16 };
            let mut add = 1u16 << z;
            let mut x = (1 << (sym_bits + 1)) - weight;
            for (j, at) in pointers.iter_mut().enumerate() {
                let y = (weight + ((sum - j as i32 - 1) & 3)) >> 2;
                if x >= y {
                    for _ in 0..y {
                        put(at, e)?;
                        e.w = e.w.wrapping_add(add);
                    }
                    x -= y;
                } else {
                    for _ in 0..x {
                        put(at, e)?;
                        e.w = e.w.wrapping_add(add);
                    }
                    z -= 1;
                    add >>= 1;
                    e.bits = z as u8;
                    e.w = 0;
                    e.x >>= 1;
                    for _ in 0..y - x {
                        put(at, e)?;
                        e.w = e.w.wrapping_add(add);
                    }
                    x = weight;
                }
            }
        } else {
            let mut bits: u32 = ((1 << weight) - 1) << (sum & 3);
            bits |= bits >> 4;
            for ww in weight..2 * weight {
                let idx = bits.trailing_zeros() as usize;
                bits &= bits - 1;
                let w_bits = ww.ilog2() as i32;
                let shift = l_bits - w_bits;
                put(&mut pointers[idx & 3], Ent { symbol, bits: shift as u8, x: (1 << shift) - 1, w: ((l - 1) & (ww << shift)) as u16 })?;
            }
        }
        sum += weight;
    }
    Ok(())
}
