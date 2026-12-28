// SPDX-FileCopyrightText: the authors of CUE4Parse
// SPDX-FileCopyrightText: 2026 stringwright, changed
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::bits::*;

pub(crate) fn run(mode: usize, out: &mut [u8], p: &[u8], list: &[u32], first: (usize, usize), second: (usize, usize), switched: bool) {
    match mode {
        0 => each(out, p, list, first, second, switched, mode0),
        1 => each(out, p, list, first, second, switched, mode1),
        2 => each(out, p, list, first, second, switched, mode2),
        3 => each(out, p, list, first, second, switched, mode3),
        4 => each(out, p, list, first, second, switched, mode4),
        5 => each(out, p, list, first, second, switched, mode5),
        6 => each(out, p, list, first, second, switched, mode6),
        _ => each(out, p, list, first, second, switched, mode7),
    }
}

#[inline(always)]
fn each(out: &mut [u8], p: &[u8], list: &[u32], (a, a_stride): (usize, usize), (b, b_stride): (usize, usize), switched: bool, mode: impl Fn(&[u8], usize, usize, bool) -> (u64, u64)) {
    for (i, &block) in list.iter().enumerate() {
        let (lo, hi) = mode(p, a + i * a_stride, b + i * b_stride, switched);
        let block = block as usize * 16;
        out[block..block + 8].copy_from_slice(&lo.to_le_bytes());
        out[block + 8..block + 16].copy_from_slice(&hi.to_le_bytes());
    }
}

fn mode0(p: &[u8], a: usize, b: usize, switched: bool) -> (u64, u64) {
    let (lo_in, hi_in) = (u64_at(p, a), u64_at(p, b));
    let (mut r, mut g, mut bl) = (field(lo_in, 0, 24), field(lo_in, 24, 24), field(lo_in, 48, 16) | (field(hi_in, 0, 8) << 16));
    if switched {
        to_rgb_msb(&mut r, &mut g, &mut bl, 0x88_8888);
    }
    let lo = 1 | field(hi_in, 8, 4) << 1 | r << 5 | g << 29 | bl << 53;
    (lo, (bl >> 11) | (hi_in & !0x1fff))
}

fn mode1(p: &[u8], a: usize, b: usize, switched: bool) -> (u64, u64) {
    let (rgbs, extra) = (u64_at(p, a), u64_at(p, b));
    let mut r = compact16_6x4(rgbs & 0x003f_003f_003f_003f);
    let mut g = compact16_6x4((rgbs >> 5) & 0x003e_003e_003e_003e);
    let mut bl = compact16_6x4((rgbs >> 10) & 0x003e_003e_003e_003e);
    let low = expand2_6x4(extra & 0xff);
    g |= low & 0x41041;
    bl |= (low >> 1) & 0x41041;
    if switched {
        to_rgb_msb(&mut r, &mut g, &mut bl, 0x82_0820);
    }
    (0x2 | ((extra >> 6) & 0xfc) | g << 32 | bl << 56 | r << 8, (bl >> 8) | (extra & !0xffff))
}

fn mode2(p: &[u8], a: usize, b: usize, switched: bool) -> (u64, u64) {
    let (e0, e1, index) = (u64_at(p, a), u32_at(p, a + 8) as u64, u32_at(p, b) as u64);
    let mut r = compact16_5x4(e0 >> 1) | compact16_5x2(e1 >> 1) << 20;
    let mut g = compact16_5x4(e0 >> 6) | compact16_5x2(e1 >> 6) << 20;
    let mut bl = compact16_5x4(e0 >> 11) | compact16_5x2(e1 >> 11) << 20;
    let part = compact16_1x4(e0) | compact16_1x2(e1) << 4;
    if switched {
        to_rgb_msb(&mut r, &mut g, &mut bl, 0x2108_4210);
    }
    (0x4 | part << 3 | r << 9 | g << 39, (g >> 25) | bl << 5 | (index & !7) << 32)
}

fn mode3(p: &[u8], a: usize, b: usize, switched: bool) -> (u64, u64) {
    let (e0, e1, index) = (u64_at(p, a), u32_at(p, a + 8) as u64, u32_at(p, b) as u64);
    let mut r = compact24_7x3(e0) | (e1 & 0x00_7f00) << 13;
    let mut g = compact24_7x3(e0 >> 8) | (e1 & 0x7f_0000) << 5;
    let mut bl = compact24_7x2(e0 >> 16) | compact24_7x2(e1) << 14;
    let part = compact8_1x8(e0 >> 7);
    if switched {
        to_rgb_msb(&mut r, &mut g, &mut bl, 0x810_2040);
    }
    (0x8 | (part & 0x3f) << 4 | r << 10 | g << 38, (g >> 26) | bl << 2 | (part & 0xc0) << 24 | index << 32)
}

fn mode4(p: &[u8], a: usize, b: usize, switched: bool) -> (u64, u64) {
    let lo_in = u32_at(p, a) as u64 | u16_at(p, a + 4) << 32;
    let (hi0, hi1) = (u16_at(p, b), u64_at(p, b + 2));
    let mut rgba = field(lo_in, 2, 40);
    if switched {
        let y = (rgba & 0x3ff).wrapping_mul(1 + (1 << 10) + (1 << 20));
        let rest = ((rgba >> 10) & 0x3ff) | (rgba & 0xff_fff0_0000);
        rgba = packed_add(y, rest, 0x84_2108_4210, !0x84_2108_4210);
    }
    let rotation = field(hi0, 0, 2);
    let shift = (0u64.wrapping_sub(rotation) & 3) * 10;
    let swap = (rgba ^ (rgba << shift)) & 0xff_c000_0000;
    rgba ^= swap;
    rgba ^= swap >> shift;
    // Widens both alphas from five bits to six, and puts the last bit of each in.
    rgba = rgba.wrapping_add(rgba & 0x0ff_c000_0000);
    rgba = rgba.wrapping_add(rgba & 0x1f0_0000_0000);
    rgba |= (((lo_in & 3) * 0x21) & 0x41) << 30;
    (0x10 | rotation << 5 | field(lo_in, 42, 1) << 7 | field(hi0, 2, 14) << 50 | rgba << 8, hi1)
}

fn mode5(p: &[u8], a: usize, b: usize, switched: bool) -> (u64, u64) {
    let (mut ends, index) = (u64_at(p, a), u64_at(p, b));
    let rotation = index & 3;
    let mut lo = 0x20 | rotation << 6;
    if switched {
        let mut r = ends & 0x0000_00fe_0000_00fe;
        let mut g = (ends >> 8) & 0x0000_00fe_0000_00fe;
        let mut bl = (ends >> 16) & 0x0000_00fe_0000_00fe;
        to_rgb(&mut r, &mut g, &mut bl, 0x80_0000_0080, 0x7e_0000_007e);
        ends = r | bl << 16 | (ends & 0xff01_0101_ff01_0101) | g << 8;
        let shift = (0u64.wrapping_sub(rotation) & 3) << 3;
        let swap = (ends ^ (ends << shift)) & 0xff00_0000_ff00_0000;
        ends ^= swap;
        ends ^= swap >> shift;
        lo |= compact32_7x2(ends >> 9) << 22 | compact32_7x2(ends >> 17) << 36 | compact32_7x2(ends >> 1) << 8;
        lo |= ((ends >> 24) & 0xff) << 50;
    } else {
        let shift = (0u64.wrapping_sub(rotation) & 3) << 4;
        let swap = (ends ^ (ends << shift)) & 0xffff_0000_0000_0000;
        ends ^= swap;
        ends ^= swap >> shift;
        lo |= ((ends >> 48) & 0xff) << 50 | compact8_7x6(ends >> 1) << 8;
    }
    lo |= ((ends >> 56) & 0x3f) << 58;
    (lo, ((ends >> 62) & 3) | (index & !3))
}

fn mode6(p: &[u8], a: usize, b: usize, switched: bool) -> (u64, u64) {
    let (ends, index) = (u64_at(p, a), u64_at(p, b));
    let mut lo = 0x40;
    if switched {
        let (mut r, mut g, mut bl) = (compact32_7x2(ends), compact32_7x2(ends >> 8), compact32_7x2(ends >> 16));
        to_rgb_msb(&mut r, &mut g, &mut bl, 0x2040);
        lo |= r << 7 | g << 21 | bl << 35 | compact32_7x2(ends >> 24) << 49;
    } else {
        lo |= compact8_7x8(ends) << 7;
    }
    (lo | (ends & (1 << 63)), index)
}

fn mode7(p: &[u8], a: usize, b: usize, switched: bool) -> (u64, u64) {
    let prgbs = u64_at(p, a);
    let rest = u32_at(p, a + 8) as u64 | (u32_at(p, b) as u64) << 32;
    // CUE4Parse shifts the four p-bits of the switched path in 32 bits, which loses two of them.
    let (lo, hi) = if switched {
        let (mut r, mut g, mut bl) = (compact16_5x4(prgbs >> 1), compact16_5x4(prgbs >> 6), compact16_5x4(prgbs >> 11));
        to_rgb_msb(&mut r, &mut g, &mut bl, 0x8_4210);
        let lo = 0x80 | r << 14 | g << 34 | bl << 54 | field(rest, 28, 6) << 8;
        (lo, (bl >> 10) | field(rest, 8, 20) << 10 | compact16_1x4(prgbs) << 30)
    } else {
        let rgb = (expand4_5x12(prgbs) << 1) | expand1_5x12(rest >> 12);
        let alpha = (expand4_5x4(prgbs >> 48) << 1) | expand1_5x4(rest >> 24);
        (0x80 | rgb << 14 | field(rest, 28, 6) << 8, (rgb >> 50) | alpha << 10 | field(rest, 8, 4) << 30)
    };
    (lo, hi | (rest & !0x3_ffff_ffff))
}

// The indices of a mode 5 block: 1 for the colour and 0 for the alpha of every pixel.
const ALL_ALIKE: u64 = 0xaaaa_aaac;

pub(crate) fn solid(out: &mut [u8], p: &[u8], first: usize, list: &[u32], switched: bool) {
    let bit6 = (0x40u64 << 8) | (0x40 << 22) | (0x40 << 36);
    let low7 = (0x7fu64 << 8) | (0x7f << 22) | (0x7f << 36);
    let (mut t, mut at) = (0, first);
    while t < list.len() {
        let (mut r, mut g, mut b) = (p[at] as u64, p[at + 1] as u64, p[at + 2] as u64);
        if switched {
            let y = r;
            r = (y + g) & 0xff;
            g = y;
            b = (y + b) & 0xff;
        }
        let mut colour = g << 22 | b << 36 | r << 8;
        let shifted = colour << 6;
        colour = ((colour >> 1) & low7).wrapping_sub(colour & !low7);
        colour = colour.wrapping_add(shifted.wrapping_add(shifted & bit6));
        colour |= (p[at + 3] as u64) << 50 | 0x20;
        let same = u32_at(p, at);
        loop {
            let block = list[t] as usize * 16;
            out[block..block + 8].copy_from_slice(&colour.to_le_bytes());
            out[block + 8..block + 16].copy_from_slice(&ALL_ALIKE.to_le_bytes());
            t += 1;
            at += 4;
            if t >= list.len() || u32_at(p, at) != same {
                break;
            }
        }
    }
}
