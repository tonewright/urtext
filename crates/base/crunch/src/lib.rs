// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Decodes textures packed by [Crunch](https://github.com/BinomialLLC/crunch), in
//! [the form that Unity has used](https://github.com/Unity-Technologies/crunch/tree/unity) since 2017.3,
//! to the BC1 or BC3 blocks of each level.
//!
//! All levels share a palette of the endpoints that blocks use, and one of their selectors. A block has the endpoints of the
//! block before it, those of the one above, or an entry coded as a step from the last. Its selectors are always an entry.
//!
//! The original form has the same head but codes its palettes and blocks in other ways, and is refused. The checksums in the
//! head are not checked, so a damaged texture can decode to wrong blocks.

#![warn(missing_debug_implementations)]

mod codes;
mod palette;

use std::fmt;
use std::ops::Range;

use codes::{Bits, Codes};
use palette::Palette;

const MARK: [u8; 2] = *b"Hx";
// The place of the offset of the first level.
const LEVELS: usize = 70;
// Where the head states the size and the place of the tables, and the palettes: of the endpoints, then 8 bytes on of the
// selectors.
const TABLES: usize = 65;
const COLOUR: usize = 33;
const ALPHA: usize = 49;
const MOST_LEVELS: usize = 16;
const LEVEL: Refused = Refused::Corrupt("a level");

/// The blocks that a texture is decoded to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Blocks {
    /// BC1 (DXT1), 8 bytes for four by four pixels.
    Bc1,
    /// BC3 (DXT5), 16 bytes for four by four pixels.
    Bc3,
}

/// Why a texture is not decoded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Refused {
    /// It does not begin as a texture packed by Crunch does.
    Mark,
    /// Its blocks are of another format, by the number that Crunch gives it.
    Format(u8),
    /// It has another number of faces than one.
    Faces(u8),
    /// It is in the original form of Crunch, which Unity used before 2017.3.
    Original,
    /// The part that the text names is damaged.
    Corrupt(&'static str),
}

/// A packed texture, with its palettes decoded.
pub struct Texture<'a> {
    blocks: Blocks,
    width: u32,
    height: u32,
    levels: Vec<&'a [u8]>,
    // Where the four blocks of a group have their endpoints from.
    sources: Codes,
    colour: Channel,
    alpha: Option<Channel>,
}

struct Channel {
    palette: Palette,
    // How far the entry of a block lies from that of the last, and which selectors it has.
    steps: Codes,
    selectors: Codes,
}

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Refused::Mark => f.write_str("not a texture packed by Crunch"),
            Refused::Format(format) => write!(f, "Crunch's format {format} is not supported"),
            Refused::Faces(faces) => write!(f, "a texture of {faces} faces is not supported"),
            Refused::Original => f.write_str("the original form of Crunch is not supported"),
            Refused::Corrupt(part) => write!(f, "{part} of a texture packed by Crunch is damaged"),
        }
    }
}

impl std::error::Error for Refused {}

impl fmt::Debug for Texture<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Texture").field("blocks", &self.blocks()).field("width", &self.width).field("height", &self.height).field("levels", &self.levels.len()).finish_non_exhaustive()
    }
}

impl Blocks {
    /// The size of a block in bytes.
    pub fn size(self) -> usize {
        match self {
            Blocks::Bc1 => 8,
            Blocks::Bc3 => 16,
        }
    }
}

impl<'a> Texture<'a> {
    /// Reads the head of a packed texture and its palettes, which all levels share.
    pub fn open(bytes: &'a [u8]) -> Result<Texture<'a>, Refused> {
        if !bytes.starts_with(&MARK) {
            return Err(Refused::Mark);
        }
        let length = bytes.get(6..10).map_or(usize::MAX, number);
        let head = Head(bytes.get(..length).filter(|bytes| bytes.len() >= LEVELS).ok_or(Refused::Corrupt("the length"))?);
        let (levels, faces, format) = (usize::from(head.0[16]), head.0[17], head.0[18]);
        if faces != 1 {
            return Err(Refused::Faces(faces));
        }
        let blocks = match format {
            0 => Blocks::Bc1,
            2 => Blocks::Bc3,
            _ => return Err(Refused::Format(format)),
        };
        let (width, height) = (head.at(12..14) as u32, head.at(14..16) as u32);
        if width == 0 || height == 0 || levels == 0 || levels > MOST_LEVELS || LEVELS + 4 * levels > head.0.len() {
            return Err(Refused::Corrupt("the head"));
        }
        let starts = (0..levels).map(|n| head.at(LEVELS + 4 * n..LEVELS + 4 * n + 4)).chain([head.0.len()]).collect::<Vec<_>>();
        let levels = starts.windows(2).map(|level| head.0.get(level[0]..level[1])).collect::<Option<_>>().ok_or(Refused::Corrupt("the place of a level"))?;

        let (mut tables, part) = (Bits::new(head.part(TABLES + 2, TABLES..TABLES + 2)?), |at: usize| Ok((head.part(at, at + 3..at + 6)?, head.at(at + 6..at + 8))));
        let sources = Codes::read(&mut tables)?;
        let colour = Channel::new(Palette::colour(part(COLOUR)?, part(COLOUR + 8)?)?, &mut tables)?;
        let alpha = match blocks {
            Blocks::Bc1 => None,
            Blocks::Bc3 => Some(Channel::new(Palette::alpha(part(ALPHA)?, part(ALPHA + 8)?)?, &mut tables)?),
        };
        Ok(Texture { blocks, width, height, levels, sources, colour, alpha })
    }

    /// The blocks that its levels are decoded to.
    pub fn blocks(&self) -> Blocks {
        self.blocks
    }

    /// The width of its first level in pixels.
    pub fn width(&self) -> u32 {
        self.width
    }

    /// The height of its first level in pixels.
    pub fn height(&self) -> u32 {
        self.height
    }

    /// The number of its levels. Each is half as wide and high as the last, but at least one pixel.
    pub fn levels(&self) -> usize {
        self.levels.len()
    }

    /// Decodes level `n`, from the largest at 0, into `out`: its blocks from the first row on. Returns `false` if there is no such
    /// level, and leaves `out` with bytes of no meaning if it fails.
    pub fn level(&self, n: usize, out: &mut Vec<u8>) -> Result<bool, Refused> {
        let Some(&packed) = self.levels.get(n) else { return Ok(false) };
        let across = |pixels: u32| (pixels >> n).max(1).div_ceil(4) as usize;
        let (wide, high, size) = (across(self.width), across(self.height), self.blocks.size());
        // Every word of a block takes a bit or more. Without that rule a small file could ask for much memory.
        let len = (wide * high).checked_mul(size).filter(|len| len / 8 <= packed.len().saturating_mul(8)).ok_or(LEVEL)?;
        out.resize(len, 0);
        match &self.alpha {
            None => self.rows([&self.colour], packed, wide, out)?,
            Some(alpha) => self.rows([&self.colour, alpha], packed, wide, out)?,
        }
        Ok(true)
    }

    // Decodes the blocks of a level, which each hold a word of every one of `channels`.
    fn rows<const N: usize>(&self, channels: [&Channel; N], packed: &[u8], wide: usize, out: &mut [u8]) -> Result<(), Refused> {
        let mut bits = Bits::new(packed);
        // What the last block of each column used, and for the lower row of a group, where its next one has its own from.
        let mut above = vec![([0_usize; N], 0); wide.next_multiple_of(2)];
        let mut entries = [0; N];
        for rows in out.chunks_mut(2 * wide * 8 * N) {
            let (upper, lower) = rows.split_at_mut(wide * 8 * N);
            for (row, first) in [(upper, true), (lower, false)] {
                // A level of an odd number of blocks is coded with a column and a row more, which are passed over.
                let mut blocks = row.as_chunks_mut().0.chunks_exact_mut(N);
                let mut group = 0;
                for (column, (last, source)) in above.iter_mut().enumerate() {
                    bits.fill();
                    if first && column % 2 == 0 {
                        group = self.sources.take_if(true, &mut bits);
                    }
                    let from = if first { group & 3 } else { *source };
                    if first {
                        *source = group >> 2 & 3;
                        group >>= 4;
                    }
                    // From another entry of the palette, from the block before, or else from the one above.
                    for ((entry, last), channel) in entries.iter_mut().zip(last.iter_mut()).zip(channels) {
                        let (step, count) = (channel.steps.take_if(from == 0, &mut bits), channel.palette.endpoints.len());
                        let stepped = *entry + step;
                        let stepped = if stepped >= count { stepped - count } else { stepped };
                        *entry = if from > 1 { *last } else { stepped };
                        *last = *entry;
                    }
                    // The codes of one channel fit in what is held.
                    if N > 1 {
                        bits.fill();
                    }
                    let mut words = [0; N];
                    for ((word, channel), &entry) in words.iter_mut().zip(channels).zip(&entries) {
                        *word = channel.palette.endpoints[entry] | channel.palette.selectors[channel.selectors.take_if(true, &mut bits)];
                    }
                    if let Some(block) = blocks.next() {
                        // The colour is coded first, but its word is the last of a block.
                        block.iter_mut().rev().zip(words).for_each(|(held, word): (&mut [u8; 8], u64)| *held = word.to_le_bytes());
                    }
                }
            }
            if bits.failed() {
                return Err(LEVEL);
            }
        }
        Ok(())
    }
}

impl Channel {
    fn new(palette: Palette, tables: &mut Bits) -> Result<Channel, Refused> {
        let (steps, selectors) = (Codes::read(tables)?, Codes::read(tables)?);
        // So no block can name an entry that is not there. One whose code is damaged names the first.
        if steps.symbols().max(1) > palette.endpoints.len() || selectors.symbols().max(1) > palette.selectors.len() {
            return Err(Refused::Corrupt("a table of codes"));
        }
        Ok(Channel { palette, steps, selectors })
    }
}

// The whole file, whose head has numbers of one to four bytes, the highest first.
struct Head<'a>(&'a [u8]);

impl<'a> Head<'a> {
    fn at(&self, place: Range<usize>) -> usize {
        number(&self.0[place])
    }

    // The part whose offset is the three bytes at `offset`, and whose size lies at `size`.
    fn part(&self, offset: usize, size: Range<usize>) -> Result<&'a [u8], Refused> {
        let (from, size) = (self.at(offset..offset + 3), self.at(size));
        self.0.get(from..from + size).ok_or(Refused::Corrupt("the place of a palette"))
    }
}

fn number(bytes: &[u8]) -> usize {
    bytes.iter().fold(0, |number, &byte| number << 8 | usize::from(byte))
}

#[cfg(test)]
mod tests;
