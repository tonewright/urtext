// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::{stream, MERMAID};

/// One command of Mermaid's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// Up to 7 literals, then a match of up to 15 bytes, as far back as the last where that is none and of 3 or more where not.
    Short(usize, Option<u16>, usize),
    /// 64 literals or more.
    Literals(usize),
    /// A match this far back of 91 bytes or more.
    Near(u16, usize),
    /// A match of 8 bytes or more from this far before the half it lies in.
    Far(u32, usize),
}

impl Step {
    /// How many bytes its match makes.
    pub fn matched(self) -> usize {
        match self {
            Step::Literals(_) => 0,
            Step::Short(.., matched) | Step::Near(_, matched) | Step::Far(_, matched) => matched,
        }
    }
}

/// The LZ runs of one chunk of a Mermaid block.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mermaid {
    /// What comes before: the eight bytes a block opens with, or a whole chunk.
    pub before: Vec<u8>,
    /// Every command's literals, then those after the last of each half.
    pub literals: Vec<u8>,
    /// The commands of its two halves, the first of 65,536 bytes where there is a second.
    pub halves: [Vec<Step>; 2],
    /// How many bytes it makes, the eight a block opens with among them.
    pub size: usize,
    /// Whether each literal is added to the byte its last match stood back.
    pub delta: bool,
}

impl Mermaid {
    /// What it decodes to, byte by byte; none where a match lies before the block, or a half makes too much or too little.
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

    /// The whole block, its streams written by `pack`, and the near distances among them where `split`.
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

    /// The whole block, its streams stored.
    pub fn block(&self) -> Vec<u8> {
        self.packed(&|bytes| stream(0, bytes, 0), false)
    }
}
