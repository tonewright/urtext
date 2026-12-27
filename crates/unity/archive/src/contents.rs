// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt;
use std::ops::Range;

use read_at::ReadAt;
use urtext_blocks::{room, Blocks};
use urtext_cursor::{Ranges, Refused};

use crate::{Archive, Entry};

// The most packed bytes that are read at once, unless one block has more.
const MOST_READ: u64 = 4 << 20;

/// Reads the files in an archive. Keep one per thread while reading an archive: it keeps the last block it had to
/// decode for a part of it, and the next part asked for is often in the same block.
///
/// An archive packed with LZMA can be one block, which every thread that reads it then decodes and keeps whole.
pub struct Contents<'a> {
    archive: &'a Archive,
    source: &'a dyn ReadAt,
    blocks: Blocks,
    stored: Vec<u8>,
    decoded: Vec<u8>,
    // The index of the block in `decoded`.
    held: Option<usize>,
}

/// A file in an archive, read by range through [`Ranges`].
pub struct Member<'c, 'a> {
    contents: &'c mut Contents<'a>,
    entry: &'c Entry,
}

impl fmt::Debug for Contents<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Contents").field("archive", &self.archive).finish_non_exhaustive()
    }
}

impl fmt::Debug for Member<'_, '_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Member").field("entry", &self.entry).finish_non_exhaustive()
    }
}

impl<'a> Contents<'a> {
    /// Creates a reader of `archive`, which `source` holds.
    pub fn new(archive: &'a Archive, source: &'a dyn ReadAt) -> Self {
        Contents { archive, source, blocks: Blocks::default(), stored: Vec::new(), decoded: Vec::new(), held: None }
    }

    /// Turns to another archive, which `source` holds. This is faster than a new reader for each of many small archives, as
    /// the buffers and decoders are kept.
    pub fn turn_to(&mut self, archive: &'a Archive, source: &'a dyn ReadAt) {
        (self.archive, self.source, self.held) = (archive, source, None);
    }

    /// Returns `entry`, one of the archive's, to read by range.
    pub fn member<'c>(&'c mut self, entry: &'c Entry) -> Member<'c, 'a> {
        Member { contents: self, entry }
    }

    fn fill(&mut self, content: Range<u64>, out: &mut [u8]) -> Result<(), Refused> {
        let blocks = self.archive.blocks();
        let (mut index, last) = (self.archive.holding(content.start), self.archive.holding(content.end - 1));
        while index <= last {
            let first = &blocks[index];
            let alike = |n: &usize| blocks[*n].codec.is_none() == first.codec.is_none() && (first.codec.is_none() || blocks[n + 1].stored - first.stored <= MOST_READ);
            let stop = index + 1 + (index + 1..=last).take_while(alike).count();
            if first.codec.is_none() {
                let part = content.start.max(first.at)..content.end.min(blocks[stop].at);
                let to = (part.start - content.start) as usize..(part.end - content.start) as usize;
                self.source.read_at(first.stored + part.start - first.at, &mut out[to])?;
            } else {
                self.unpack(index..stop, &content, out)?;
            }
            index = stop;
        }
        Ok(())
    }

    // Puts what `run`, which are packed blocks, holds of `content` in its place in `out`.
    fn unpack(&mut self, run: Range<usize>, content: &Range<u64>, out: &mut [u8]) -> Result<(), Refused> {
        let blocks = self.archive.blocks();
        let from = blocks[run.start + usize::from(self.held == Some(run.start))].stored;
        let len = (blocks[run.end].stored - from) as usize;
        room(&mut self.stored, len)?;
        if len > 0 {
            self.source.read_at(from, &mut self.stored[..len])?;
        }
        for index in run {
            let (block, end) = (&blocks[index], blocks[index + 1].at);
            let part = content.start.max(block.at)..content.end.min(end);
            let to = &mut out[(part.start - content.start) as usize..(part.end - content.start) as usize];
            if self.held != Some(index) {
                let codec = block.codec.expect("is packed");
                let stored = &mut self.stored[(block.stored - from) as usize..(blocks[index + 1].stored - from) as usize];
                let packed = match &self.archive.scramble {
                    Some(scramble) => scramble.unscramble(stored)?,
                    None => stored,
                };
                if part == (block.at..end) {
                    self.blocks.decode(codec, packed, to)?;
                    continue;
                }
                let size = (end - block.at) as usize;
                self.held = None;
                room(&mut self.decoded, size)?;
                self.blocks.decode(codec, packed, &mut self.decoded[..size])?;
                self.held = Some(index);
            }
            to.copy_from_slice(&self.decoded[(part.start - block.at) as usize..(part.end - block.at) as usize]);
        }
        Ok(())
    }
}

impl Ranges for Member<'_, '_> {
    fn len(&self) -> u64 {
        self.entry.size
    }

    fn range(&mut self, from: u64, len: usize, out: &mut Vec<u8>) -> Result<(), Refused> {
        out.truncate(len);
        let end = from.checked_add(len as u64).filter(|&end| end <= self.entry.size).ok_or(Refused::Short)?;
        // The entry can be another archive's.
        let end = self.entry.at.checked_add(end).filter(|&end| end <= self.contents.archive.len()).ok_or(Refused::Short)?;
        room(out, len)?;
        let read = if len == 0 { Ok(()) } else { self.contents.fill(end - len as u64..end, out) };
        if read.is_err() {
            out.clear();
        }
        read
    }
}
