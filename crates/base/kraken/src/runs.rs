// SPDX-FileCopyrightText: 2016 Powzix, for ooz
// SPDX-FileCopyrightText: the authors of oozextract
// SPDX-FileCopyrightText: 2026 stringwright, changed
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::lz::Streams;
use crate::{check, Corrupt, Res};
use std::hint::select_unpredictable;
use std::ptr::{read_unaligned, write_unaligned};

const SLACK: usize = 32;
const _: () = assert!(usize::BITS >= 64);

#[allow(clippy::too_many_arguments)]
pub(crate) fn run(streams: &Streams, scratch: &[u8], input: &[u8], window: &mut [u8], pos: usize, count: usize, offs: &[i32], lens: &[i32]) -> Res<()> {
    if streams.delta {
        commands::<true>(streams, scratch, input, window, pos, count, offs, lens)
    } else {
        commands::<false>(streams, scratch, input, window, pos, count, offs, lens)
    }
}

#[allow(clippy::too_many_arguments)]
fn commands<const DELTA: bool>(streams: &Streams, scratch: &[u8], input: &[u8], window: &mut [u8], pos: usize, count: usize, offs: &[i32], lens: &[i32]) -> Res<()> {
    let lit = streams.literals.backing(input, scratch);
    let lit_len = streams.literals.len;
    let commands = &streams.commands.backing(input, scratch)[..streams.commands.len];
    let end = pos + count;
    let mut d = pos + if pos == 0 { 8 } else { 0 };
    check(d >= 8 && end <= window.len() && d <= end, "LZ chunk")?;
    let (room, lit_room) = (window.len().checked_sub(SLACK), lit.len().checked_sub(SLACK));
    let (room, lit_room) = (room.map_or(0, |r| r.min(end) + 1), lit_room.map_or(0, |r| r.min(lit_len) + 1));
    let mut w = window.as_mut_ptr();
    let mut recent = [-8i32; 3];
    let (mut last, mut l, mut o, mut n) = (8usize, 0usize, 0usize, 0usize);
    let next = |n: &mut usize| -> Res<usize> {
        let v = *lens.get(*n).ok_or(Corrupt("LZ lengths"))?;
        *n += 1;
        u32::try_from(v).map(|v| v as usize).map_err(|_| Corrupt("LZ lengths"))
    };
    for &f in commands {
        let mut literals = (f & 3) as usize;
        let idx = (f >> 6) as usize & 3;
        let short = ((f >> 2) & 0xF) as usize;
        if literals == 3 {
            literals = next(&mut n)?;
        }
        let new = offs.get(o).copied().unwrap_or(0);
        let odd = idx & 1 != 0;
        let low = select_unpredictable(odd, recent[1], recent[0]);
        let high = select_unpredictable(odd, new, recent[2]);
        let offset = select_unpredictable(idx >= 2, high, low);
        let third = select_unpredictable(idx >= 2, recent[1], recent[2]);
        let second = select_unpredictable(idx >= 1, recent[0], recent[1]);
        recent = [offset, second, third];
        o += usize::from(idx == 3);
        let matched = if short != 15 { short + 2 } else { next(&mut n)?.saturating_add(14) };
        let back = (offset as u32).wrapping_neg() as usize;
        let stop = d + literals + matched;
        if o <= offs.len() && stop < room && l + literals < lit_room && back.wrapping_sub(8) <= d + literals - 8 && (!DELTA || last >= 8) {
            // SAFETY: the window holds `stop + SLACK` bytes and the literals `l + literals + SLACK`, checked just above
            // (`room` and `lit_room` are one past the last such end, and zero where the slice is shorter than the
            // slack); every length is below 2^32 and `usize` is 64 bits, so none of the sums wraps. Each copy writes
            // and reads at most 16 bytes past its count, inside that slack. Reads of the window start at `d - last`
            // and `d + literals - back`, at least zero: `last` was checked against the position its match was copied
            // to, no later than `d`, and `back` against `d + literals` above. With both at least 8, an 8-byte chunk
            // reads only bytes an earlier chunk or command wrote, so over-written slack is never read before it is
            // written again. `w` is the window's pointer, taken again after every use of the window.
            debug_assert!(stop + SLACK <= window.len() && l + literals + SLACK <= lit.len());
            unsafe { fast::<DELTA>(w, lit.as_ptr(), d, l, literals, last, back, matched) };
        } else {
            check(o <= offs.len() && literals <= lit_len - l && matched <= end - d && literals <= end - d - matched, "LZ commands")?;
            check(offset <= 0 && back <= d + literals, "LZ offsets")?;
            copy_literals::<DELTA>(window, lit, d, l, literals, last);
            copy_match(window, d + literals, back, matched);
            w = window.as_mut_ptr();
        }
        d += literals + matched;
        l += literals;
        last = back;
    }
    check(o == offs.len() && n == lens.len(), "LZ commands")?;
    let rest = end - d;
    check(rest == lit_len - l, "LZ literals")?;
    copy_literals::<DELTA>(window, lit, d, l, rest, last);
    Ok(())
}

fn copy_literals<const DELTA: bool>(window: &mut [u8], lit: &[u8], d: usize, l: usize, n: usize, last: usize) {
    let lit = &lit[l..l + n];
    if !DELTA {
        window[d..d + n].copy_from_slice(lit);
    } else if last >= 8 {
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
    } else {
        for k in (0..n).step_by(8) {
            let m = 8.min(n - k);
            let mut sum = [0u8; 8];
            for (i, s) in sum[..m].iter_mut().enumerate() {
                *s = lit[k + i].wrapping_add(window[d + k + i - last]);
            }
            window[d + k..d + k + m].copy_from_slice(&sum[..m]);
        }
    }
}

fn copy_match(window: &mut [u8], d: usize, back: usize, n: usize) {
    let s = d - back;
    let step = if back >= 8 { back } else { 8 };
    let mut k = 0;
    while k < n {
        let m = step.min(n - k);
        window.copy_within(s + k..s + k + m, d + k);
        k += m;
    }
}

#[allow(clippy::too_many_arguments)]
#[inline(always)]
unsafe fn fast<const DELTA: bool>(w: *mut u8, lit: *const u8, d: usize, l: usize, literals: usize, last: usize, back: usize, matched: usize) {
    if !DELTA {
        if literals <= 16 {
            copy16(w.add(d), lit.add(l));
        } else {
            std::ptr::copy_nonoverlapping(lit.add(l), w.add(d), literals);
        }
    } else {
        add8(w.add(d), lit.add(l), w.add(d - last));
        let mut k = 8;
        while k < literals {
            add8(w.add(d + k), lit.add(l + k), w.add(d + k - last));
            k += 8;
        }
    }
    let (to, from) = (w.add(d + literals), w.add(d + literals - back));
    copy8(to, from);
    copy8(to.add(8), from.add(8));
    let mut k = 16;
    while k < matched {
        copy8(to.add(k), from.add(k));
        k += 8;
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
