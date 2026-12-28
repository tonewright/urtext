// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt;
use std::ops::Range;

use read_at::ReadAt;
use urtext_blocks::{room, Blocks};
use urtext_cursor::{Ranges, Refused};

use crate::kept::Kept;
use crate::{Archive, Entry};

// The most packed bytes that are read at once, unless one block has more. It keeps a thread's buffer small. Other
// sizes were not measured.
const MOST_READ: u64 = 4 << 20;

/// The buffers and decoders that read an archive. Keep one per thread, and lend it to [`Archive::read`] and the
/// [`Contents`] of one archive after another. It keeps the last blocks of which it decoded a part, as the next part asked for
/// is often in one of them: at most 16 of open archives, of 4 MB together unless one alone is larger.
#[derive(Default)]
pub struct Unpacker {
    pub(crate) blocks: Blocks,
    stored: Vec<u8>,
    kept: Kept,
    decoded: u64,
}

impl Unpacker {
    /// The number of bytes in all the blocks it has decoded, each time it decoded them. A program that reads parts of files by
    /// turns can bound its work by it, as a file of a few KB can hold a block of many MB.
    pub fn decoded(&self) -> u64 {
        self.decoded
    }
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
    fn unpack(&mut self, mut run: Range<usize>, content: &Range<u64>, out: &mut [u8]) -> Result<(), Refused> {
        let (blocks, token) = (&self.archive.blocks, &self.archive.token);
        let Unpacker { blocks: decoder, stored, kept, decoded: total } = &mut *self.unpacker;
        let put = |out: &mut [u8], index: usize, decoded: &[u8]| {
            let (at, part) = (blocks[index].at, content.start.max(blocks[index].at)..content.end.min(blocks[index + 1].at));
            out[(part.start - content.start) as usize..(part.end - content.start) as usize].copy_from_slice(&decoded[(part.start - at) as usize..(part.end - at) as usize]);
        };
        while let Some(decoded) = kept.find(token, run.start).filter(|_| !run.is_empty()) {
            put(out, run.start, decoded);
            run.start += 1;
        }
        if run.is_empty() {
            return Ok(());
        }
        let from = blocks[run.start].stored;
        let len = (blocks[run.end].stored - from) as usize;
        room(stored, len)?;
        self.source.read_at(from, &mut stored[..len])?;
        for index in run {
            if let Some(decoded) = kept.find(token, index) {
                put(out, index, decoded);
                continue;
            }
            let (block, end) = (&blocks[index], blocks[index + 1].at);
            *total += end - block.at;
            let codec = block.codec.expect("is packed");
            let stored = &mut stored[(block.stored - from) as usize..(blocks[index + 1].stored - from) as usize];
            let packed = match &self.archive.scramble {
                Some(scramble) => scramble.unscramble(stored)?,
                None => stored,
            };
            if content.start <= block.at && end <= content.end {
                decoder.decode(codec, packed, &mut out[(block.at - content.start) as usize..(end - content.start) as usize])?;
            } else {
                let decoded = kept.keep(token, index, (end - block.at) as usize, |whole| decoder.decode(codec, packed, whole))?;
                put(out, index, decoded);
            }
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
