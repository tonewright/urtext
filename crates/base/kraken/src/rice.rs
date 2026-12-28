// SPDX-FileCopyrightText: 2016 Powzix, for ooz
// SPDX-FileCopyrightText: the authors of oozextract
// SPDX-FileCopyrightText: 2026 stringwright, changed
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::fetch::{be32, Bits, FILLED};
use crate::{check, Corrupt, Res};

#[rustfmt::skip]
const VALUE: [u32; 256] = [
    0x80000000, 0x00000007, 0x10000006, 0x00000006, 0x20000005, 0x00000105, 0x10000005, 0x00000005,
    0x30000004, 0x00000204, 0x10000104, 0x00000104, 0x20000004, 0x00010004, 0x10000004, 0x00000004,
    0x40000003, 0x00000303, 0x10000203, 0x00000203, 0x20000103, 0x00010103, 0x10000103, 0x00000103,
    0x30000003, 0x00020003, 0x10010003, 0x00010003, 0x20000003, 0x01000003, 0x10000003, 0x00000003,
    0x50000002, 0x00000402, 0x10000302, 0x00000302, 0x20000202, 0x00010202, 0x10000202, 0x00000202,
    0x30000102, 0x00020102, 0x10010102, 0x00010102, 0x20000102, 0x01000102, 0x10000102, 0x00000102,
    0x40000002, 0x00030002, 0x10020002, 0x00020002, 0x20010002, 0x01010002, 0x10010002, 0x00010002,
    0x30000002, 0x02000002, 0x11000002, 0x01000002, 0x20000002, 0x00000012, 0x10000002, 0x00000002,
    0x60000001, 0x00000501, 0x10000401, 0x00000401, 0x20000301, 0x00010301, 0x10000301, 0x00000301,
    0x30000201, 0x00020201, 0x10010201, 0x00010201, 0x20000201, 0x01000201, 0x10000201, 0x00000201,
    0x40000101, 0x00030101, 0x10020101, 0x00020101, 0x20010101, 0x01010101, 0x10010101, 0x00010101,
    0x30000101, 0x02000101, 0x11000101, 0x01000101, 0x20000101, 0x00000111, 0x10000101, 0x00000101,
    0x50000001, 0x00040001, 0x10030001, 0x00030001, 0x20020001, 0x01020001, 0x10020001, 0x00020001,
    0x30010001, 0x02010001, 0x11010001, 0x01010001, 0x20010001, 0x00010011, 0x10010001, 0x00010001,
    0x40000001, 0x03000001, 0x12000001, 0x02000001, 0x21000001, 0x01000011, 0x11000001, 0x01000001,
    0x30000001, 0x00000021, 0x10000011, 0x00000011, 0x20000001, 0x00001001, 0x10000001, 0x00000001,
    0x70000000, 0x00000600, 0x10000500, 0x00000500, 0x20000400, 0x00010400, 0x10000400, 0x00000400,
    0x30000300, 0x00020300, 0x10010300, 0x00010300, 0x20000300, 0x01000300, 0x10000300, 0x00000300,
    0x40000200, 0x00030200, 0x10020200, 0x00020200, 0x20010200, 0x01010200, 0x10010200, 0x00010200,
    0x30000200, 0x02000200, 0x11000200, 0x01000200, 0x20000200, 0x00000210, 0x10000200, 0x00000200,
    0x50000100, 0x00040100, 0x10030100, 0x00030100, 0x20020100, 0x01020100, 0x10020100, 0x00020100,
    0x30010100, 0x02010100, 0x11010100, 0x01010100, 0x20010100, 0x00010110, 0x10010100, 0x00010100,
    0x40000100, 0x03000100, 0x12000100, 0x02000100, 0x21000100, 0x01000110, 0x11000100, 0x01000100,
    0x30000100, 0x00000120, 0x10000110, 0x00000110, 0x20000100, 0x00001100, 0x10000100, 0x00000100,
    0x60000000, 0x00050000, 0x10040000, 0x00040000, 0x20030000, 0x01030000, 0x10030000, 0x00030000,
    0x30020000, 0x02020000, 0x11020000, 0x01020000, 0x20020000, 0x00020010, 0x10020000, 0x00020000,
    0x40010000, 0x03010000, 0x12010000, 0x02010000, 0x21010000, 0x01010010, 0x11010000, 0x01010000,
    0x30010000, 0x00010020, 0x10010010, 0x00010010, 0x20010000, 0x00011000, 0x10010000, 0x00010000,
    0x50000000, 0x04000000, 0x13000000, 0x03000000, 0x22000000, 0x02000010, 0x12000000, 0x02000000,
    0x31000000, 0x01000020, 0x11000010, 0x01000010, 0x21000000, 0x01001000, 0x11000000, 0x01000000,
    0x40000000, 0x00000030, 0x10000020, 0x00000020, 0x20000010, 0x00001010, 0x10000010, 0x00000010,
    0x30000000, 0x00002000, 0x10001000, 0x00001000, 0x20000000, 0x00100000, 0x10000000, 0x00000000,
];

pub(crate) struct Rice {
    p: usize,
    bitpos: u32,
}

pub(crate) struct Range {
    pub(crate) symbol: u16,
    pub(crate) num: u16,
}

pub(crate) struct Ranges {
    all: [Range; 129],
    len: usize,
}

impl Ranges {
    pub(crate) fn iter(&self) -> impl Iterator<Item = &Range> {
        self.all[..self.len].iter()
    }
}

impl Rice {
    pub(crate) fn after(bits: &Bits) -> Rice {
        let p = bits.p - ((FILLED - bits.bitpos + 7) >> 3) as isize;
        Rice { p: p.max(0) as usize, bitpos: ((bits.bitpos - FILLED) & 7) as u32 }
    }

    pub(crate) fn resume(&self, bits: &mut Bits) {
        bits.bitpos = FILLED;
        bits.p = self.p as isize;
        bits.bits = 0;
        bits.refill();
        bits.bits <<= self.bitpos;
        bits.bitpos += self.bitpos as i32;
    }
}

pub(crate) fn lengths(data: &[u8], mut dst: &mut [u8], rice: &mut Rice) -> Res<()> {
    let mut p = rice.p;
    check(p < data.len(), "Rice code")?;
    let mut count = -(rice.bitpos as i32);
    let mut v = (data[p] as usize) & (255 >> rice.bitpos);
    p += 1;
    loop {
        if v == 0 {
            count += 8;
        } else {
            let x = VALUE[v] as i32;
            let low = count.wrapping_add(x & 0x0f0f0f0f).to_le_bytes();
            let high = ((x >> 4) & 0x0f0f0f0f).to_le_bytes();
            let n = dst.len().min(4);
            dst[..n].copy_from_slice(&low[..n]);
            if dst.len() > 4 {
                let n = (dst.len() - 4).min(4);
                dst[4..4 + n].copy_from_slice(&high[..n]);
            }
            let step = v.count_ones() as usize;
            if dst.len() <= step {
                for _ in dst.len()..step {
                    v &= v - 1;
                }
                break;
            }
            dst = &mut dst[step..];
            count = x >> 28;
        }
        check(p < data.len(), "Rice code")?;
        v = data[p] as usize;
        p += 1;
    }
    let mut bitpos = 0;
    if v & 1 == 0 {
        check(v != 0, "Rice code")?;
        bitpos = 8 - v.trailing_zeros();
        p -= 1;
    }
    rice.p = p;
    rice.bitpos = bitpos;
    Ok(())
}

pub(crate) fn low_bits(data: &[u8], mut dst: &mut [u8], width: usize, rice: &mut Rice) -> Res<()> {
    if width == 0 {
        return Ok(());
    }
    let mut p = rice.p;
    let bitpos = rice.bitpos;
    let need = bitpos as usize + width * dst.len();
    check((need + 7) >> 3 < data.len().saturating_sub(p), "Rice code")?;
    rice.p = p + (need >> 3);
    rice.bitpos = (need & 7) as u32;
    while !dst.is_empty() {
        let word = be32(data, p as isize);
        let bits = match width {
            1 => {
                let b = ((word >> (24 - bitpos)) & 0xFF) as u64;
                let b = (b | (b << 28)) & 0xF0000000F;
                let b = (b | (b << 14)) & 0x3000300030003;
                (b | (b << 7)) & 0x0101010101010101
            }
            2 => {
                let b = ((word >> (16 - bitpos)) & 0xFFFF) as u64;
                let b = (b | (b << 24)) & 0xFF000000FF;
                let b = (b | (b << 12)) & 0xF000F000F000F;
                (b | (b << 6)) & 0x0303030303030303
            }
            3 => {
                let b = ((word >> (8 - bitpos)) & 0xFFFFFF) as u64;
                let b = (b | (b << 20)) & 0xFFF00000FFF;
                let b = (b | (b << 10)) & 0x3F003F003F003F;
                (b | (b << 5)) & 0x0707070707070707
            }
            _ => return Err(Corrupt("Rice code")),
        };
        p += width;
        let n = dst.len().min(8);
        let mut bytes = [0; 8];
        bytes[..n].copy_from_slice(&dst[..n]);
        let v = (u64::from_le_bytes(bytes) << width).wrapping_add(bits.swap_bytes());
        dst[..n].copy_from_slice(&v.to_le_bytes()[..n]);
        dst = &mut dst[n..];
    }
    Ok(())
}

pub(crate) fn ranges(count: i32, fluff: usize, lens: &[u8], bits: &mut Bits) -> Res<Ranges> {
    let mut at = count as usize;
    let next = |at: &mut usize| -> Res<i32> {
        let v = *lens.get(*at).ok_or(Corrupt("Rice ranges"))? as i32;
        *at += 1;
        Ok(v)
    };
    let mut sym = 0;
    if fluff & 1 != 0 {
        bits.refill();
        let v = next(&mut at)?;
        check(v < 8, "Rice ranges")?;
        sym = bits.take(v + 1) + (1 << (v + 1)) - 1;
    }
    let mut used = 0;
    let mut ranges = Ranges { all: std::array::from_fn(|_| Range { symbol: 0, num: 0 }), len: 0 };
    for _ in 0..fluff >> 1 {
        bits.refill();
        let v = next(&mut at)?;
        check(v < 9, "Rice ranges")?;
        let num = bits.take(v) + (1 << v);
        let v = next(&mut at)?;
        check(v < 8, "Rice ranges")?;
        let space = bits.take(v + 1) + (1 << (v + 1)) - 1;
        *ranges.all.get_mut(ranges.len).ok_or(Corrupt("Rice ranges"))? = Range { symbol: sym as u16, num: num as u16 };
        ranges.len += 1;
        used += num;
        sym += num + space;
    }
    check(sym < 256 && used < count && sym + count - used <= 256, "Rice ranges")?;
    *ranges.all.get_mut(ranges.len).ok_or(Corrupt("Rice ranges"))? = Range { symbol: sym as u16, num: (count - used) as u16 };
    ranges.len += 1;
    Ok(ranges)
}
