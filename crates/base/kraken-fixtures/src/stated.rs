// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::bits::{facing, High};

/// How a chunk writes the distances it states.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Distances {
    /// A byte each and the bits it asks for.
    Plain,
    /// Another code's byte and bits, each a multiple of this, at most 128, and what is over in a stream of its own; none
    /// is over where it is 1.
    Scaled(u8),
}

// The distances and the lengths a chunk states, as Kraken and Leviathan both write them.
pub(crate) struct Stated {
    distances: Distances,
    codes: Vec<u8>,
    over: Vec<u8>,
    /// A byte each.
    pub(crate) lengths: Vec<u8>,
    /// What the bytes of either leave over.
    pub(crate) bits: Vec<u8>,
}

impl Stated {
    pub(crate) fn new(distances: Distances, stated: &[u32], lengths: &[usize]) -> Stated {
        let long: Vec<u32> = lengths.iter().filter(|&&len| len >= 255).map(|&len| len as u32 - 255).collect();
        let mut sides = [High::default(), High::default()];
        gamma(&mut sides[1], long.len() as u32 + 1);
        let (mut codes, mut over) = (Vec::new(), Vec::new());
        for (n, &back) in stated.iter().enumerate() {
            codes.push(match distances {
                Distances::Plain => plain(&mut sides[n % 2], back),
                Distances::Scaled(scale) => {
                    over.push((back % u32::from(scale)) as u8);
                    scaled(&mut sides[n % 2], back / u32::from(scale) + 8)
                }
            });
        }
        for (n, &len) in long.iter().enumerate() {
            let size = (len + 64).ilog2() - 6;
            sides[n % 2].put(0, size);
            sides[n % 2].put(len + 64, size + 7);
        }
        let [ahead, behind] = sides.map(High::bytes);
        Stated { distances, codes, over, lengths: lengths.iter().map(|&len| len.min(255) as u8).collect(), bits: facing(ahead, behind) }
    }

    pub(crate) fn distances(&self, pack: &dyn Fn(&[u8]) -> Vec<u8>) -> Vec<u8> {
        let mut out = match self.distances {
            Distances::Plain => Vec::new(),
            Distances::Scaled(scale) => vec![scale + 127],
        };
        out.extend(pack(&self.codes));
        if !matches!(self.distances, Distances::Plain | Distances::Scaled(1)) {
            out.extend(pack(&self.over));
        }
        out
    }
}

fn gamma(side: &mut High, value: u32) {
    side.put(0, value.ilog2());
    side.put(value, value.ilog2() + 1);
}

fn plain(side: &mut High, back: u32) -> u8 {
    let (high, low) = ((back + 248) >> 4, (back + 248) & 0xf);
    let size = high.ilog2();
    side.put(high - (1 << size), size);
    ((size - 4) << 4 | low) as u8
}

fn scaled(side: &mut High, value: u32) -> u8 {
    let size = value.ilog2() - 3;
    side.put(value & ((1 << size) - 1), size);
    (size << 3 | (value >> size) & 7) as u8
}
