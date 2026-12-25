// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::bits::{facing, High};
use crate::stream;

/// How far back a match lies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Back {
    /// As far as one of the last three did, 0 the last.
    Recent(usize),
    /// This many bytes, eight or more.
    Stated(u32),
}

/// Literals, then a match.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Run {
    /// How many literals.
    pub literals: usize,
    /// How far back the match lies.
    pub back: Back,
    /// How long the match is, two or more.
    pub matched: usize,
}

/// How a chunk writes the distances it states.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Distances {
    /// A byte each and the bits it asks for.
    Plain,
    /// Another code's byte and bits, each a multiple of this, at most 128, and what is over in a stream of its own; none
    /// is over where it is 1.
    Scaled(u8),
}

/// The LZ runs of a block's first chunk.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lz {
    /// The eight bytes it opens with.
    pub first: [u8; 8],
    /// Every run's literals, then those after the last.
    pub literals: Vec<u8>,
    /// Its runs.
    pub runs: Vec<Run>,
    /// Whether each literal is added to the byte its last match stood back.
    pub delta: bool,
    /// How its distances are written.
    pub distances: Distances,
}

impl Lz {
    /// What it decodes to, byte by byte; none where a match lies before the block, or the literals run out.
    pub fn decoded(&self) -> Option<Vec<u8>> {
        let (mut out, mut literals, mut recent) = (self.first.to_vec(), self.literals.iter(), [8usize; 3]);
        let mut literal = |out: &mut Vec<u8>, last: usize| {
            let from = if self.delta { out[out.len() - last] } else { 0 };
            literals.next().map(|literal| out.push(literal.wrapping_add(from)))
        };
        for run in &self.runs {
            (0..run.literals).try_for_each(|_| literal(&mut out, recent[0]))?;
            let back = match run.back {
                Back::Recent(n) => recent[n],
                Back::Stated(back) => back as usize,
            };
            match run.back {
                Back::Recent(0) => {}
                Back::Recent(1) => recent = [recent[1], recent[0], recent[2]],
                _ => recent = [back, recent[0], recent[1]],
            }
            if back > out.len() {
                return None;
            }
            (0..run.matched).for_each(|_| out.push(out[out.len() - back]));
        }
        while literal(&mut out, recent[0]).is_some() {}
        Some(out)
    }

    /// Its chunk's payload, each of its streams written by `pack`, which [`crate::chunk`] takes under the mode it says.
    pub fn payload(&self, pack: &dyn Fn(&[u8]) -> Vec<u8>) -> Vec<u8> {
        let (mut commands, mut stated, mut lengths) = (Vec::new(), Vec::new(), Vec::new());
        for run in &self.runs {
            let which = match run.back {
                Back::Recent(n) => n as u8,
                Back::Stated(back) => {
                    stated.push(back);
                    3
                }
            };
            commands.push(run.literals.min(3) as u8 | ((run.matched - 2).min(15) as u8) << 2 | which << 6);
            lengths.extend((run.literals >= 3).then(|| run.literals - 3));
            lengths.extend((run.matched > 16).then(|| run.matched - 17));
        }
        let long: Vec<u32> = lengths.iter().filter(|&&len| len >= 255).map(|&len| len as u32 - 255).collect();
        let mut sides = [High::default(), High::default()];
        gamma(&mut sides[1], long.len() as u32 + 1);
        let (mut codes, mut over) = (Vec::new(), Vec::new());
        for (n, &back) in stated.iter().enumerate() {
            codes.push(match self.distances {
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
        let mut out = self.first.to_vec();
        out.extend(pack(&self.literals));
        out.extend(pack(&commands));
        if let Distances::Scaled(scale) = self.distances {
            out.push(scale + 127);
        }
        out.extend(pack(&codes));
        if !matches!(self.distances, Distances::Plain | Distances::Scaled(1)) {
            out.extend(pack(&over));
        }
        out.extend(pack(&lengths.iter().map(|&len| len.min(255) as u8).collect::<Vec<_>>()));
        let [ahead, behind] = sides.map(High::bytes);
        out.extend(facing(ahead, behind));
        out
    }

    /// The whole block, its streams stored.
    pub fn block(&self) -> Vec<u8> {
        self.packed(&|bytes| stream(0, bytes, 0))
    }

    /// The whole block, its streams written by `pack`.
    pub fn packed(&self, pack: &dyn Fn(&[u8]) -> Vec<u8>) -> Vec<u8> {
        crate::quantum(&crate::chunk(u8::from(!self.delta), &self.payload(pack)))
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
