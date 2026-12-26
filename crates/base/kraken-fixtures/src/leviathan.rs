// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::stated::{Distances, Stated};
use crate::{stream, Back, Run, LEVIATHAN};

/// How a Leviathan chunk stores its literals. [`Leviathan::literals`] are the decoded bytes in every case.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Written {
    /// Each literal minus the byte at the last match's distance.
    Less,
    /// The literals as they are.
    Whole,
    /// As [`Written::Less`], with the first literal after each match in a stream of its own.
    Leading,
    /// As [`Written::Less`], in four streams chosen by the literal's position.
    Four,
    /// The literals as they are, in sixteen streams chosen by the high four bits of the byte before.
    Predicted,
    /// As [`Written::Less`], in sixteen streams chosen by the literal's position.
    Sixteen,
}

impl Written {
    /// All the ways, each at the index that is its mode in [`chunk`](crate::chunk).
    pub const ALL: [Written; 6] = [Written::Less, Written::Whole, Written::Leading, Written::Four, Written::Predicted, Written::Sixteen];
}

/// One LZ chunk of a Leviathan block.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Leviathan {
    /// The data before it: the eight bytes a block begins with, or a whole chunk.
    pub before: Vec<u8>,
    /// The decoded literals of every run, then those after the last run.
    pub literals: Vec<u8>,
    /// The runs of the chunk.
    pub runs: Vec<Run>,
    /// How the literals are stored.
    pub written: Written,
    /// Whether the commands are in eight streams, chosen by the position where each begins.
    pub apart: bool,
    /// How the distances are stored.
    pub distances: Distances,
}

impl Leviathan {
    /// Returns the decoded bytes and the whole block, whose streams `pack` writes. Returns `None` if a match reaches
    /// back before the block or there are too few literals.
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

    /// Returns the same as [`Leviathan::made`], with the streams stored.
    pub fn block(&self) -> Option<(Vec<u8>, Vec<u8>)> {
        self.made(&|bytes| stream(0, bytes, 0))
    }
}
