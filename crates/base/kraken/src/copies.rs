// SPDX-FileCopyrightText: 2016 Powzix, for ooz
// SPDX-FileCopyrightText: the authors of oozextract
// SPDX-FileCopyrightText: 2026 stringwright, changed
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::{check, Res};
use std::ptr::{read_unaligned, write_unaligned};

// How far past its count a quick copy may read and write.
const SLACK: usize = 32;
// Eight bytes are copied at once, so a match nearer than that and longer than it is far would read what is not yet written.
pub(crate) const NEAREST: usize = 8;
const _: () = assert!(usize::BITS >= 64);

// A block's bytes as they are made, in order: what lies past the last byte made may be written over at any time. A codec's
// loop holds it by value and no call that is not inlined takes it, so that its fields stay in registers.
pub(crate) struct Window<'a> {
    bytes: &'a mut [u8],
    // Where the chunk being made ends.
    pub(crate) end: usize,
    // One past the last end a quick copy may have, zero where there is none.
    room: usize,
}

impl<'a> Window<'a> {
    pub(crate) fn new(bytes: &'a mut [u8], end: usize) -> Res<Self> {
        check(end <= bytes.len(), "LZ chunk")?;
        let room = bytes.len().checked_sub(SLACK).map_or(0, |last| last.min(end) + 1);
        Ok(Window { bytes, end, room })
    }

    // Puts at `d` the `n` bytes `made` gives, each from its place and the byte `last` before it.
    #[inline(always)]
    pub(crate) fn each(&mut self, d: usize, n: usize, last: usize, mut made: impl FnMut(usize, u8) -> Res<u8>) -> Res<()> {
        check(d <= self.end && n <= self.end - d, "LZ commands")?;
        check((1..=d).contains(&last), "LZ offsets")?;
        for at in d..d + n {
            self.bytes[at] = made(at, self.bytes[at - last])?;
        }
        Ok(())
    }

    // Puts at `d` the next `n` of `literals`, each added to the byte `last` before it where `DELTA`.
    #[inline(always)]
    pub(crate) fn literals<const DELTA: bool>(&mut self, d: usize, literals: &mut &[u8], n: usize, last: usize) -> Res<()> {
        let lit = *literals;
        if n <= 16 && d + n < self.room && lit.len() >= 16 && (!DELTA || reaches(d, last, n)) {
            // SAFETY: `d + n` is before `room`, so the bytes hold `SLACK` past it and 16 at `d`, and the literals hold 16;
            // `last` is no more than `d`, so what is read behind lies in the bytes too.
            unsafe {
                let to = self.bytes.as_mut_ptr().add(d);
                if DELTA {
                    let from = to.sub(last);
                    add8(to, lit.as_ptr(), from);
                    if n > 8 {
                        add8(to.add(8), lit.as_ptr().add(8), from.add(8));
                    }
                } else {
                    copy16(to, lit.as_ptr());
                }
            }
        } else {
            long_literals::<DELTA>(self.bytes, self.end, d, lit, n, last)?;
        }
        *literals = &lit[n..];
        Ok(())
    }

    // Puts at `d` the next `n` of `literals`, then `matched` bytes from `back` before them, as the two above do: at once where
    // both are short.
    #[inline(always)]
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn both<const DELTA: bool>(&mut self, d: usize, literals: &mut &[u8], n: usize, last: usize, back: usize, matched: usize) -> Res<()> {
        let lit = *literals;
        if n <= 8 && matched <= 16 && d + n + matched < self.room && lit.len() >= 8 && (!DELTA || reaches(d, last, n)) && reaches(d + n, back, matched) {
            // SAFETY: `d + n + matched` is before `room`, so the bytes hold `SLACK` past it, and the literals hold 8; `last` is no
            // more than `d`, nor `back` than `d + n`, so what is read behind lies in the bytes too.
            unsafe {
                let to = self.bytes.as_mut_ptr().add(d);
                if DELTA {
                    add8(to, lit.as_ptr(), to.sub(last));
                } else {
                    copy8(to, lit.as_ptr());
                }
                let to = to.add(n);
                let from = to.sub(back).cast_const();
                copy8(to, from);
                copy8(to.add(8), from.add(8));
            }
            *literals = &lit[n..];
            return Ok(());
        }
        self.literals::<DELTA>(d, literals, n, last)?;
        self.matched::<16>(d + n, back, matched)
    }

    // Puts at `d` the `n` bytes from `back` before it on, those it makes among them; `AT_ONCE` are copied before `n` is
    // looked at, 16 or 32 as most of a codec's matches fit in.
    #[inline(always)]
    pub(crate) fn matched<const AT_ONCE: usize>(&mut self, d: usize, back: usize, n: usize) -> Res<()> {
        const { assert!(AT_ONCE == 16 || AT_ONCE == SLACK) };
        check(reaches(d, back, n), "LZ offsets")?;
        // A length is below 2^33, so the sum does not wrap; and `d` may lie past `room` with nothing left to make.
        if d + n >= self.room {
            return long_match(self.bytes, self.end, d, back, n);
        }
        // SAFETY: `d + n` is before `room`, so `SLACK` bytes lie past it, and no copy ends farther past its count.
        // `back` is no more than `d`, so each eight bytes read lie in the bytes too.
        unsafe {
            let to = self.bytes.as_mut_ptr().add(d);
            let from = to.sub(back).cast_const();
            let mut k = 0;
            while k < AT_ONCE {
                copy8(to.add(k), from.add(k));
                k += 8;
            }
            while k < n {
                copy8(to.add(k), from.add(k));
                copy8(to.add(k + 8), from.add(k + 8));
                k += 16;
            }
        }
        Ok(())
    }
}

#[inline(never)]
fn long_literals<const DELTA: bool>(bytes: &mut [u8], end: usize, d: usize, lit: &[u8], n: usize, last: usize) -> Res<()> {
    check(n <= lit.len(), "LZ literals")?;
    check(d <= end && n <= end - d, "LZ commands")?;
    check(!DELTA || reaches(d, last, n), "LZ offsets")?;
    copy_literals::<DELTA>(bytes, lit, d, 0, n, last);
    Ok(())
}

#[inline(never)]
fn long_match(bytes: &mut [u8], end: usize, d: usize, back: usize, n: usize) -> Res<()> {
    check(d <= end && n <= end - d, "LZ commands")?;
    copy_match(bytes, d, back, n);
    Ok(())
}

// Whether the bytes `back` before `d` are all made when `n` are copied from them, eight at a time.
#[inline(always)]
fn reaches(d: usize, back: usize, n: usize) -> bool {
    n.min(NEAREST) <= back && back <= d
}

fn copy_literals<const DELTA: bool>(window: &mut [u8], lit: &[u8], d: usize, l: usize, n: usize, last: usize) {
    let lit = &lit[l..l + n];
    if !DELTA {
        window[d..d + n].copy_from_slice(lit);
    } else {
        let mut k = 0;
        while k < n {
            let m = last.min(n - k);
            let (before, after) = window.split_at_mut(d + k);
            let from = &before[d + k - last..d + k - last + m];
            for ((w, &a), &b) in after[..m].iter_mut().zip(&lit[k..k + m]).zip(from) {
                *w = a.wrapping_add(b);
            }
            k += m;
        }
    }
}

fn copy_match(window: &mut [u8], d: usize, back: usize, n: usize) {
    let s = d - back;
    let mut k = 0;
    while k < n {
        let m = back.min(n - k);
        window.copy_within(s + k..s + k + m, d + k);
        k += m;
    }
}

unsafe fn copy16(to: *mut u8, from: *const u8) {
    write_unaligned(to.cast::<[u8; 16]>(), read_unaligned(from.cast::<[u8; 16]>()));
}

unsafe fn copy8(to: *mut u8, from: *const u8) {
    write_unaligned(to.cast::<u64>(), read_unaligned(from.cast::<u64>()));
}

unsafe fn add8(to: *mut u8, a: *const u8, b: *const u8) {
    const HIGH: u64 = 0x8080_8080_8080_8080;
    let (a, b) = (read_unaligned(a.cast::<u64>()), read_unaligned(b.cast::<u64>()));
    write_unaligned(to.cast::<u64>(), ((a & !HIGH) + (b & !HIGH)) ^ ((a ^ b) & HIGH));
}
