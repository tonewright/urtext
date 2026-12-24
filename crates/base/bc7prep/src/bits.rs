// SPDX-FileCopyrightText: the authors of CUE4Parse
// SPDX-FileCopyrightText: 2026 stringwright, changed
// SPDX-License-Identifier: GPL-3.0-or-later

pub(crate) fn u64_at(b: &[u8], at: usize) -> u64 {
    u64::from_le_bytes(b[at..at + 8].try_into().expect("eight bytes"))
}

pub(crate) fn u32_at(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(b[at..at + 4].try_into().expect("four bytes"))
}

pub(crate) fn u16_at(b: &[u8], at: usize) -> u64 {
    u16::from_le_bytes(b[at..at + 2].try_into().expect("two bytes")) as u64
}

pub(crate) fn field(v: u64, start: u32, width: u32) -> u64 {
    (v >> start) & ((1u64 << width) - 1)
}

pub(crate) fn packed_add(a: u64, b: u64, msb: u64, rest: u64) -> u64 {
    ((a & rest).wrapping_add(b & rest)) ^ ((a ^ b) & msb)
}

pub(crate) fn to_rgb(r: &mut u64, g: &mut u64, b: &mut u64, msb: u64, rest: u64) {
    let (y, cr, cb) = (*r, *g, *b);
    *r = packed_add(y, cr, msb, rest);
    *g = y;
    *b = packed_add(y, cb, msb, rest);
}

pub(crate) fn to_rgb_msb(r: &mut u64, g: &mut u64, b: &mut u64, msb: u64) {
    to_rgb(r, g, b, msb, !msb)
}

pub(crate) fn compact32_7x2(x: u64) -> u64 {
    (x & 0x7f) | ((x >> 25) & 0x3f80)
}

pub(crate) fn compact24_7x3(x: u64) -> u64 {
    (x & 0x7f) | ((x >> 17) & 0x3f80) | ((x >> 34) & 0x1f_c000)
}

pub(crate) fn compact24_7x2(x: u64) -> u64 {
    (x & 0x7f) | ((x >> 17) & 0x3f80)
}

pub(crate) fn compact16_1x4(x: u64) -> u64 {
    (x & 0x0001_0001_0001_0001).wrapping_mul(0x0001_0002_0004_0008) >> 48
}

pub(crate) fn compact16_1x2(x: u64) -> u64 {
    (x & 1) | ((x >> 15) & 2)
}

pub(crate) fn compact16_5x4(x: u64) -> u64 {
    let x = x & 0x001f_001f_001f_001f;
    let x = ((x >> 11) | x) & 0x0000_03ff_0000_03ff;
    ((x >> 22) | x) & 0xf_ffff
}

pub(crate) fn compact16_5x2(x: u64) -> u64 {
    (x & 0x1f) | ((x >> 11) & 0x3e0)
}

pub(crate) fn compact16_6x4(x: u64) -> u64 {
    let x = ((x >> 10) | x) & 0x0000_0fff_0000_0fff;
    ((x >> 20) | x) & 0xff_ffff
}

pub(crate) fn compact8_7x8(x: u64) -> u64 {
    let stay1 = 0x007f_007f_007f_007fu64;
    let x = ((x & (stay1 << 8)) >> 1) | (x & stay1);
    let stay2 = 0x0000_3fff_0000_3fffu64;
    let x = ((x & !stay2) >> 2) | (x & stay2);
    let stay4 = 0x0000_0000_0fff_ffffu64;
    ((x & !stay4) >> 4) | (x & stay4)
}

pub(crate) fn compact8_7x6(x: u64) -> u64 {
    let stay1 = 0x007f_007f_007fu64;
    let x = ((x & (stay1 << 8)) >> 1) | (x & stay1);
    (x & 0x000_0000_ffff) | ((x >> 2) & 0x000_0fff_c000) | ((x >> 4) & 0x3ff_f000_0000)
}

pub(crate) fn compact8_1x8(x: u64) -> u64 {
    (x & 0x0101_0101_0101_0101).wrapping_mul(0x0102_0408_1020_4080) >> 56
}

pub(crate) fn expand4_5x12(x: u64) -> u64 {
    let x = ((x & 0x0000_ffff_0000_0000) << 8) | ((x & 0x0000_0000_ffff_0000) << 4) | (x & 0xffff);
    let stay2 = 0x0000_ff00_0ff0_00ffu64;
    let x = ((x & !stay2) << 2) | (x & stay2);
    x.wrapping_add(x & 0x03c0_f03c_0f03_c0f0)
}

pub(crate) fn expand4_5x4(x: u64) -> u64 {
    let x = ((x & 0x0ff00) << 2) | (x & 0x000ff);
    x.wrapping_add(x & 0x3c0f0)
}

pub(crate) fn expand2_6x4(x: u64) -> u64 {
    let x = ((x << 8) | x) & 0x0f00f;
    ((x << 4) | x) & 0xc30c3
}

pub(crate) fn expand1_5x12(x: u64) -> u64 {
    let x = (x & 0xfff).wrapping_mul(0x1_0001_0001) & 0xf00_00f0_000f;
    x.wrapping_mul(0x1111) & 0x084_2108_4210_8421
}

pub(crate) fn expand1_5x4(x: u64) -> u64 {
    ((x & 0xf) * 0x1111) & 0x8421
}
