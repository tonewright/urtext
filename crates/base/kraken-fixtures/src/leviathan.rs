// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::stated::{Distances, Stated};
use crate::{stream, Back, Run, LEVIATHAN};

/// How a Leviathan chunk writes its literals; what it is told of them is always the bytes they make.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Written {
    /// Each less the byte its last match stood back.
    Less,
    /// As they are.
    Whole,
    /// Less that byte, the first after each match apart from the rest.
    Leading,
    /// Less that byte, in four streams by their place.
    Four,
    /// In sixteen streams by the high bits of the byte before.
    Predicted,
    /// Less that byte, in sixteen streams by their place.
    Sixteen,
}

impl Written {
    /// Every way, in the order of the mode each has.
    pub const ALL: [Written; 6] = [Written::Less, Written::Whole, Written::Leading, Written::Four, Written::Predicted, Written::Sixteen];
}

/// The LZ runs of one chunk of a Leviathan block.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Leviathan {
    /// What comes before: the eight bytes a block opens with, or a whole chunk.
    pub before: Vec<u8>,
    /// The bytes every run's literals make, then those after the last.
    pub literals: Vec<u8>,
    /// Its runs.
    pub runs: Vec<Run>,
    /// How its literals are written.
    pub written: Written,
    /// Whether its commands lie in eight streams by the place each begins at.
    pub apart: bool,
    /// How its distances are written.
    pub distances: Distances,
}

impl Leviathan {
    /// What it decodes to and its whole block, its streams written by `pack`; none where a match lies before the block, or
    /// the literals run out.
    pub fn made(&self, pack: &dyn Fn(&[u8]) -> Vec<u8>) -> Option<(Vec<u8>, Vec<u8>)> {
        let (mut out, mut literals, mut recent, mut last) = (self.before.clone(), self.literals.iter(), [8usize; 7], 8);
        let mut streams = vec![Vec::new(); [1, 1, 2, 4, 16, 16][self.written as usize]];
        let mut write = |out: &mut Vec<u8>, last: usize, leads: bool| {
            let &byte = literals.next()?;
            let less = byte.wrapping_sub(out[out.len() - last]);
            let (at, written) = match self.written {
                Written::Less => (0, less),
                Written::Whole => (0, byte),
                Written::Leading => (usize::from(leads), less),
                Written::Four => (out.len() % 4, less),
                Written::Predicted => (usize::from(out[out.len() - 1] >> 4), byte),
                Written::Sixteen => (out.len() % 16, less),
            };
            streams[at].push(written);
            out.push(byte);
            Some(())
        };
        let (mut commands, mut stated, mut ahead, mut behind) = (vec![Vec::new(); 8], Vec::new(), Vec::new(), Vec::new());
        for run in &self.runs {
            let which = match run.back {
                Back::Recent(n) => n,
                Back::Stated(back) => {
                    stated.push(back);
                    7
                }
            };
            commands[if self.apart { out.len() % 8 } else { 0 }].push((run.matched - 2).min(7) as u8 | (run.literals.min(3) as u8) << 3 | (which as u8) << 5);
            ahead.extend((run.literals >= 3).then(|| run.literals - 3));
            behind.extend((run.matched >= 9).then(|| run.matched - 9));
            (0..run.literals).try_for_each(|n| write(&mut out, last, n == 0))?;
            last = match run.back {
                Back::Recent(n) => recent[n],
                Back::Stated(back) => back as usize,
            };
            recent.copy_within(..which.min(6), 1);
            recent[0] = last;
            if last > out.len() {
                return None;
            }
            (0..run.matched).for_each(|_| out.push(out[out.len() - last]));
        }
        let mut leads = true;
        while write(&mut out, last, leads).is_some() {
            leads = false;
        }
        ahead.extend(behind.into_iter().rev());
        let stated = Stated::new(self.distances, &stated, &ahead);
        let several = |streams: &[Vec<u8>]| [vec![0x80], streams.iter().flat_map(|bytes| pack(bytes)).collect()].concat();
        let mut chunk = stated.distances(pack);
        chunk.extend(pack(&stated.lengths));
        chunk.extend(if streams.len() == 1 { pack(&streams[0]) } else { several(&streams) });
        chunk.extend(if self.apart { [vec![0x83], several(&commands)].concat() } else { pack(&commands[0]) });
        chunk.extend(stated.bits);
        Some((out, crate::block_of(LEVIATHAN, &self.before, self.written as u8, &chunk)))
    }

    /// What it decodes to and its whole block, its streams stored; none as [`Leviathan::made`].
    pub fn block(&self) -> Option<(Vec<u8>, Vec<u8>)> {
        self.made(&|bytes| stream(0, bytes, 0))
    }
}
