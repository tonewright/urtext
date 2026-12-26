// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::{stream, MERMAID};

/// A command of a Mermaid chunk.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// Up to 7 literals, then a match of up to 15 bytes, at the last distance if none is given and else of at least 3.
    Short(usize, Option<u16>, usize),
    /// At least 64 literals.
    Literals(usize),
    /// A match at this distance, of at least 91 bytes.
    Near(u16, usize),
    /// A match of at least 8 bytes, copied from this far before the start of the half it is in.
    Far(u32, usize),
}

impl Step {
    /// The length of the command's match, 0 if it has none.
    pub fn matched(self) -> usize {
        match self {
            Step::Literals(_) => 0,
            Step::Short(.., matched) | Step::Near(_, matched) | Step::Far(_, matched) => matched,
        }
    }
}

/// One LZ chunk of a Mermaid block.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mermaid {
    /// The data before it: the eight bytes a block begins with, or a whole chunk.
    pub before: Vec<u8>,
    /// The stored literals of every command, and after each half's commands the rest of its literals.
    pub literals: Vec<u8>,
    /// The commands of the two halves. The first half decodes to 65,536 bytes if there is a second.
    pub halves: [Vec<Step>; 2],
    /// The number of bytes the chunk decodes to, including the eight that a block begins with.
    pub size: usize,
    /// Whether each literal is added to the byte at the last match's distance.
    pub delta: bool,
}

impl Mermaid {
    /// Returns the decoded bytes. Returns `None` if a match reaches back before the block, there are too few literals,
    /// or a half does not decode to its size.
    pub fn decoded(&self) -> Option<Vec<u8>> {
        let (mut out, mut literals, mut last) = (self.before.clone(), self.literals.iter(), 8);
        let mut put = |out: &mut Vec<u8>, n: usize, last: usize| {
            (0..n).try_for_each(|_| {
                let from = if self.delta { *out.get(out.len().checked_sub(last)?)? } else { 0 };
                literals.next().map(|literal| out.push(literal.wrapping_add(from)))
            })
        };
        let copied = |out: &mut Vec<u8>, n: usize, last: usize| {
            (0..n).try_for_each(|_| {
                let byte = *out.get(out.len().checked_sub(last)?)?;
                out.push(byte);
                Some(())
            })
        };
        for (n, half) in self.halves.iter().enumerate() {
            let begin = self.start() + (n << 16);
            let end = (self.start() + self.size).min(begin + (1 << 16));
            for &step in half {
                match step {
                    Step::Short(literals, back, matched) => {
                        put(&mut out, literals, last)?;
                        last = back.map_or(last, usize::from);
                        copied(&mut out, matched, last)?;
                    }
                    Step::Literals(n) => put(&mut out, n, last)?,
                    Step::Near(back, matched) => {
                        last = back.into();
                        copied(&mut out, matched, last)?;
                    }
                    Step::Far(back, matched) => {
                        last = out.len().checked_sub(begin)? + back as usize;
                        copied(&mut out, matched, last)?;
                    }
                }
            }
            let rest = end.max(begin).checked_sub(out.len().max(begin))?;
            put(&mut out, rest, last)?;
        }
        (out.len() == self.start() + self.size).then_some(out)
    }

    fn start(&self) -> usize {
        self.before.len() / crate::CHUNK * crate::CHUNK
    }

    /// Returns the whole block, whose streams `pack` writes. `split` stores the near distances as two such streams, of
    /// their high and their low bytes.
    pub fn packed(&self, pack: &dyn Fn(&[u8]) -> Vec<u8>, split: bool) -> Vec<u8> {
        let (mut near, mut far, mut lengths) = (Vec::new(), [Vec::new(), Vec::new()], Vec::new());
        let mut length = |n: usize| match n {
            0..=251 => lengths.push(n as u8),
            n => {
                let low = 252 + (n & 3);
                lengths.push(low as u8);
                lengths.extend((((n - low) / 4) as u16).to_le_bytes());
            }
        };
        let commands = [0, 1].map(|half| {
            let coded = self.halves[half].iter().map(|&step| match step {
                Step::Short(literals, back, matched) => {
                    near.extend(back);
                    (literals | matched << 3) as u8 | if back.is_none() { 0x80 } else { 0 }
                }
                Step::Literals(n) => {
                    length(n - 64);
                    0
                }
                Step::Near(back, matched) => {
                    near.push(back);
                    length(matched - 91);
                    1
                }
                Step::Far(back, matched) => {
                    far[half].push(back);
                    match matched {
                        8..=28 => matched as u8 - 5,
                        _ => {
                            length(matched - 29);
                            2
                        }
                    }
                }
            });
            coded.collect::<Vec<u8>>()
        });
        let mut out = pack(&self.literals);
        out.extend(pack(&commands.concat()));
        if self.size > 1 << 16 {
            out.extend((commands[0].len() as u16).to_le_bytes());
        }
        if split {
            out.extend([0xff; 2]);
            out.extend(pack(&near.iter().map(|back| (back >> 8) as u8).collect::<Vec<_>>()));
            out.extend(pack(&near.iter().map(|&back| back as u8).collect::<Vec<_>>()));
        } else {
            out.extend((near.len() as u16).to_le_bytes());
            near.iter().for_each(|back| out.extend(back.to_le_bytes()));
        }
        let counts = far.each_ref().map(|far| far.len() as u32);
        out.extend(&(counts[0].min(0xfff) << 12 | counts[1].min(0xfff)).to_le_bytes()[..3]);
        counts.iter().filter(|&&count| count >= 0xfff).for_each(|&count| out.extend((count as u16).to_le_bytes()));
        far.iter().flatten().for_each(|back| out.extend(&back.to_le_bytes()[..3]));
        out.extend(lengths);
        crate::block_of(MERMAID, &self.before, u8::from(!self.delta), &out)
    }

    /// Returns the whole block, with its streams stored.
    pub fn block(&self) -> Vec<u8> {
        self.packed(&|bytes| stream(0, bytes, 0), false)
    }
}
