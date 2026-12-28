// SPDX-FileCopyrightText: 2016 Powzix, for ooz
// SPDX-FileCopyrightText: the authors of oozextract
// SPDX-FileCopyrightText: 2026 stringwright, changed
// SPDX-License-Identifier: GPL-3.0-or-later

#[inline(always)]
pub(crate) fn byte(data: &[u8], at: isize) -> u8 {
    usize::try_from(at).ok().and_then(|at| data.get(at)).copied().unwrap_or(0)
}

#[inline(always)]
fn word(data: &[u8], at: isize) -> [u8; 4] {
    match usize::try_from(at).ok().and_then(|at| data.get(at..at.checked_add(4)?)).and_then(|w| <[u8; 4]>::try_from(w).ok()) {
        Some(w) => w,
        None => padded(data, at),
    }
}

#[cold]
#[inline(never)]
fn padded(data: &[u8], at: isize) -> [u8; 4] {
    [byte(data, at), byte(data, at + 1), byte(data, at + 2), byte(data, at + 3)]
}

#[inline(always)]
pub(crate) fn le32(data: &[u8], at: isize) -> u32 {
    u32::from_le_bytes(word(data, at))
}

#[inline(always)]
pub(crate) fn be32(data: &[u8], at: isize) -> u32 {
    u32::from_be_bytes(word(data, at))
}

#[inline(always)]
pub(crate) fn be24(data: &[u8], at: isize) -> u32 {
    u32::from_be_bytes([0, byte(data, at), byte(data, at + 1), byte(data, at + 2)])
}

#[inline(always)]
pub(crate) fn le16(data: &[u8], at: isize) -> u32 {
    u16::from_le_bytes([byte(data, at), byte(data, at + 1)]) as u32
}

// The least bits held after a refill. `bitpos` is this less the bits held.
pub(crate) const FILLED: i32 = 24;

pub(crate) struct Bits<'a> {
    pub(crate) data: &'a [u8],
    pub(crate) p: isize,
    pub(crate) bits: u32,
    pub(crate) bitpos: i32,
}

impl<'a> Bits<'a> {
    pub(crate) fn forward(data: &'a [u8], p: isize) -> Bits<'a> {
        let mut bits = Bits { data, p, bits: 0, bitpos: FILLED };
        bits.refill();
        bits
    }

    pub(crate) fn backward(data: &'a [u8], p: isize) -> Bits<'a> {
        let mut bits = Bits { data, p, bits: 0, bitpos: FILLED };
        bits.refill_back();
        bits
    }

    #[inline(always)]
    pub(crate) fn refill(&mut self) {
        if self.bitpos > 0 && self.bitpos <= FILLED && self.p >= 0 && self.p as usize + 4 <= self.data.len() {
            let k = (self.bitpos + 7) >> 3;
            self.bits |= be32(self.data, self.p) >> (FILLED - self.bitpos);
            self.p += k as isize;
            self.bitpos -= 8 * k;
            return;
        }
        while self.bitpos > 0 {
            self.bits |= (byte(self.data, self.p) as u32).wrapping_shl(self.bitpos as u32);
            self.bitpos -= 8;
            self.p += 1;
        }
    }

    #[inline(always)]
    pub(crate) fn refill_back(&mut self) {
        if self.bitpos > 0 && self.bitpos <= FILLED && self.p >= 4 && self.p as usize <= self.data.len() {
            let k = (self.bitpos + 7) >> 3;
            self.bits |= le32(self.data, self.p - 4) >> (FILLED - self.bitpos);
            self.p -= k as isize;
            self.bitpos -= 8 * k;
            return;
        }
        while self.bitpos > 0 {
            self.p -= 1;
            self.bits |= (byte(self.data, self.p) as u32).wrapping_shl(self.bitpos as u32);
            self.bitpos -= 8;
        }
    }

    #[inline(always)]
    pub(crate) fn bit(&mut self) -> bool {
        let r = self.bits >> 31;
        self.bits <<= 1;
        self.bitpos += 1;
        r != 0
    }

    #[inline(always)]
    pub(crate) fn take(&mut self, n: i32) -> i32 {
        let r = self.bits.wrapping_shr(32u32.wrapping_sub(n as u32)) & if n == 0 { 0 } else { u32::MAX };
        self.bits = self.bits.checked_shl(n as u32).unwrap_or(0);
        self.bitpos = self.bitpos.wrapping_add(n);
        r as i32
    }

    #[inline(always)]
    pub(crate) fn zeros(&self) -> i32 {
        self.bits.leading_zeros() as i32
    }

    pub(crate) fn fluff(&mut self, symbols: i32) -> usize {
        if symbols >= 256 {
            return 0;
        }
        let x = (257 - symbols).min(symbols) * 2;
        let y = (x - 1).max(1).ilog2() as i32 + 1;
        let v = self.bits >> (32 - y);
        let z = (1u32 << y) - x as u32;
        if (v >> 1) >= z {
            self.bits <<= y;
            self.bitpos += y;
            (v - z) as usize
        } else {
            self.bits <<= y - 1;
            self.bitpos += y - 1;
            (v >> 1) as usize
        }
    }

    pub(crate) fn at(&self) -> isize {
        self.p - ((FILLED - self.bitpos) >> 3) as isize
    }
}
