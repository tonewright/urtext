// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt;
use std::ops::Range;
use std::sync::Arc;

use read_at::ReadAt;
use urtext_blocks::{room, Blocks};
use urtext_cursor::{Ranges, Refused};

use crate::{Archive, Entry};

// The most packed bytes that are read at once, unless one block has more.
const MOST_READ: u64 = 4 << 20;

/// The buffers and decoders that read an archive. Keep one per thread, and lend it to [`Archive::read`] and the
/// [`Contents`] of one archive after another. It keeps the last block it had to decode for a part of it, as the next part asked for is often in the same
/// block.
#[derive(Default)]
pub struct Unpacker {
    pub(crate) blocks: Blocks,
    stored: Vec<u8>,
    decoded: Vec<u8>,
    // Which block is in `decoded`: the token of its archive, and its index there.
    held: Option<(Arc<()>, usize)>,
}

/// Reads the files in an archive.
///
/// An archive packed with LZMA can be one block, which every thread that reads it then decodes and keeps whole.
pub struct Contents<'a> {
    archive: &'a Archive,
    source: &'a dyn ReadAt,
    unpacker: &'a mut Unpacker,
}

/// A file in an archive, read by range through [`Ranges`].
pub struct Member<'c, 'a> {
    contents: &'c mut Contents<'a>,
    entry: Entry<'c>,
}

impl fmt::Debug for Unpacker {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Unpacker").finish_non_exhaustive()
    }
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
    pub fn new(archive: &'a Archive, source: &'a dyn ReadAt, unpacker: &'a mut Unpacker) -> Self {
        Contents { archive, source, unpacker }
    }

    /// Returns `entry` to read by range. Reading fails with [`Refused::Missing`] if it is another archive's.
    pub fn member<'c>(&'c mut self, entry: Entry<'c>) -> Member<'c, 'a> {
        Member { contents: self, entry }
    }

    fn fill(&mut self, content: Range<u64>, out: &mut [u8]) -> Result<(), Refused> {
        let blocks = &self.archive.blocks;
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
        let (blocks, unpacker) = (&self.archive.blocks, &mut *self.unpacker);
        let mut held = unpacker.held.as_ref().filter(|(token, _)| Arc::ptr_eq(token, &self.archive.token)).map(|&(_, index)| index);
        let from = blocks[run.start + usize::from(held == Some(run.start))].stored;
        let len = (blocks[run.end].stored - from) as usize;
        room(&mut unpacker.stored, len)?;
        if len > 0 {
            self.source.read_at(from, &mut unpacker.stored[..len])?;
        }
        for index in run {
            let (block, end) = (&blocks[index], blocks[index + 1].at);
            let part = content.start.max(block.at)..content.end.min(end);
            let to = &mut out[(part.start - content.start) as usize..(part.end - content.start) as usize];
            if held != Some(index) {
                let codec = block.codec.expect("is packed");
                let stored = &mut unpacker.stored[(block.stored - from) as usize..(blocks[index + 1].stored - from) as usize];
                let packed = match &self.archive.scramble {
                    Some(scramble) => scramble.unscramble(stored)?,
                    None => stored,
                };
                if part == (block.at..end) {
                    unpacker.blocks.decode(codec, packed, to)?;
                    continue;
                }
                let size = (end - block.at) as usize;
                unpacker.held = None;
                room(&mut unpacker.decoded, size)?;
                unpacker.blocks.decode(codec, packed, &mut unpacker.decoded[..size])?;
                (held, unpacker.held) = (Some(index), Some((self.archive.token.clone(), index)));
            }
            to.copy_from_slice(&unpacker.decoded[(part.start - block.at) as usize..(part.end - block.at) as usize]);
        }
        Ok(())
    }
}

impl Ranges for Member<'_, '_> {
    fn len(&self) -> u64 {
        self.entry.size()
    }

    fn range(&mut self, from: u64, len: usize, out: &mut Vec<u8>) -> Result<(), Refused> {
        out.truncate(len);
        if !std::ptr::eq(self.entry.archive, self.contents.archive) {
            return Err(Refused::Missing(format!("the archive that holds {}", self.entry.path()).into()));
        }
        let end = from.checked_add(len as u64).filter(|&end| end <= self.len()).ok_or(Refused::Short)?;
        room(out, len)?;
        let at = self.entry.file.at;
        let read = if len == 0 { Ok(()) } else { self.contents.fill(at + from..at + end, out) };
        if read.is_err() {
            out.clear();
        }
        read
    }
}
