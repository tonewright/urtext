// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::codes::{Bits, Codes};
use crate::Refused;

const DAMAGED: Refused = Refused::Corrupt("a palette");

// What the blocks of one channel are made of. The word of a block is one of its endpoints and one of its selectors.
pub(crate) struct Palette {
    pub(crate) endpoints: Vec<u64>,
    pub(crate) selectors: Vec<u64>,
}

// The bytes of a list, and how many entries they hold.
type Packed<'a> = (&'a [u8], usize);

impl Palette {
    // Two colours of 5, 6 and 5 bits, and a selector of two bits for each pixel.
    pub(crate) fn colour(endpoints: Packed, selectors: Packed) -> Result<Palette, Refused> {
        let mut bits = Bits::new(endpoints.0);
        let (five, six) = (Codes::read(&mut bits)?, Codes::read(&mut bits)?);
        let parts = [(&five, 11, 31), (&six, 5, 63), (&five, 0, 31), (&five, 27, 31), (&six, 21, 63), (&five, 16, 31)];
        let mut last = [0; 6];
        let endpoints = list(endpoints, 6, bits, |bits| {
            last.iter_mut().zip(parts).enumerate().map(|(n, (last, (codes, place, most)))| {
                if n % 3 == 0 {
                    bits.fill();
                }
                *last = (*last + codes.take_if(true, bits)) & most;
                (*last as u64) << place
            }).sum()
        })?;
        // A step along the line between the colours, for the two bits that BC1 has for it.
        let stored = |line: u64| ((line ^ line << 1) & 0xaaaa_aaaa) | (line >> 1 & 0x5555_5555);
        Ok(Palette { endpoints, selectors: selected(selectors, 4, |line| stored(line) << 32)? })
    }

    // Two values of a byte, and a selector of three bits for each pixel.
    pub(crate) fn alpha(endpoints: Packed, selectors: Packed) -> Result<Palette, Refused> {
        // In the order of the steps along the line between the values, what BC3 has for each.
        const STORED: [u64; 8] = [0, 2, 3, 4, 5, 6, 7, 1];
        let mut bits = Bits::new(endpoints.0);
        let (codes, mut last) = (Codes::read(&mut bits)?, [0; 2]);
        let endpoints = list(endpoints, 2, bits, |bits| {
            bits.fill();
            last = last.map(|last| (last + codes.take_if(true, bits)) & 0xff);
            (last[0] | last[1] << 8) as u64
        })?;
        let stored = |line: u64| (0..16).map(|pixel| STORED[(line >> (3 * pixel) & 7) as usize] << (3 * pixel)).sum::<u64>();
        Ok(Palette { endpoints, selectors: selected(selectors, 6, |line| stored(line) << 16)? })
    }
}

// The selectors of a block are coded for two pixels at once, each as what changed since the last block.
fn selected(packed: Packed, width: usize, stored: impl Fn(u64) -> u64) -> Result<Vec<u64>, Refused> {
    let mut bits = Bits::new(packed.0);
    let (codes, mut line) = (Codes::read(&mut bits)?, 0);
    // The original form codes a difference of each pixel, with a symbol past these for a first selector.
    if codes.symbols() > 1 << width {
        return Err(Refused::Original);
    }
    list(packed, 8, bits, |bits| {
        for pair in 0..8 {
            if pair % 3 == 0 {
                bits.fill();
            }
            line ^= (codes.take_if(true, bits) as u64) << (pair * width);
        }
        stored(line)
    })
}

// Each entry is of `codes` codes, which take a bit or more. Without that rule a small file could ask for much memory.
fn list((bytes, entries): Packed, codes: usize, mut bits: Bits, mut next: impl FnMut(&mut Bits) -> u64) -> Result<Vec<u64>, Refused> {
    if entries * codes > bytes.len().saturating_mul(8) {
        return Err(DAMAGED);
    }
    let all = (0..entries).map(|_| next(&mut bits)).collect();
    if bits.failed() { Err(DAMAGED) } else { Ok(all) }
}
