// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::stated::{Distances, Stated};
use crate::{stream, KRAKEN};

/// How far back a match lies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Back {
    /// As far as one of the last did, 0 the last: of three in Kraken, of seven in Leviathan.
    Recent(usize),
    /// This many bytes, eight or more but where Leviathan's is no longer than it is far.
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

/// The LZ runs of one chunk of a block.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lz {
    /// What comes before: the eight bytes a block opens with, or a whole chunk.
    pub before: Vec<u8>,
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
        let (mut out, mut literals, mut recent) = (self.before.clone(), self.literals.iter(), [8usize; 3]);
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

    /// The whole block, its streams written by `pack`.
    pub fn packed(&self, pack: &dyn Fn(&[u8]) -> Vec<u8>) -> Vec<u8> {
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
        let stated = Stated::new(self.distances, &stated, &lengths);
        let mut out = pack(&self.literals);
        out.extend(pack(&commands));
        out.extend(stated.distances(pack));
        out.extend(pack(&stated.lengths));
        out.extend(stated.bits);
        crate::block_of(KRAKEN, &self.before, u8::from(!self.delta), &out)
    }

    /// The whole block, its streams stored.
    pub fn block(&self) -> Vec<u8> {
        self.packed(&|bytes| stream(0, bytes, 0))
    }
}
