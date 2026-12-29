// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::borrow::Cow;
use std::fmt;
use std::ops::Range;
use std::sync::Arc;

use urtext_blocks::Codec;
use urtext_cursor::Refused;

use crate::archive::{Archive, Block, File, Unscramble};
use crate::Unpacker;

// LZ4, which packs most lists, makes at most 255 bytes of one. By other codecs a small file could ask for gigabytes.
const MOST: u64 = 256;

/// What an archive's list states, as its reader finds it. It becomes an [`Archive`] once all of it adds up, and fails
/// with [`Refused::Malformed`] where it cannot.
#[derive(Default)]
pub struct Listing {
    files: Vec<File>,
    blocks: Vec<Block>,
    size: u64,
    stored: u64,
}

impl fmt::Debug for Listing {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Listing").field("files", &self.files.len()).field("blocks", &self.blocks.len()).finish_non_exhaustive()
    }
}

impl Listing {
    /// Returns the `size` bytes that an archive's list was packed into `packed` from, before they are parsed. Fails if they
    /// are more than 256 times as many, which no real list is.
    pub fn unpack<'p>(unpacker: &mut Unpacker, codec: Option<Codec>, packed: &'p [u8], size: u32) -> Result<Cow<'p, [u8]>, Refused> {
        let (size, held) = (u64::from(size), packed.len() as u64);
        let Some(codec) = codec.filter(|_| size <= held * MOST) else {
            return if size == held { Ok(Cow::Borrowed(packed)) } else { Err(Refused::Malformed("the size of an archive's list")) };
        };
        let mut list = Vec::new();
        unpacker.blocks.whole(codec, packed, size, &mut list)?;
        Ok(Cow::Owned(list))
    }

    /// Adds a file: its name, the offset of its first byte in the archive's content, its size, and whether it is a
    /// serialized file.
    pub fn entry(&mut self, path: &[u8], at: u64, size: u64, serialized: bool) -> Result<(), Refused> {
        let path = std::str::from_utf8(path).map_err(|_| Refused::Malformed("the name of a file"))?.to_string();
        self.files.push(File { path, size, serialized, at });
        Ok(())
    }

    /// Adds the block that follows the ones added: its size, the number of bytes stored for it, and its codec, unless it
    /// is not packed.
    pub fn block(&mut self, size: u32, stored: u32, codec: Option<Codec>) -> Result<(), Refused> {
        let (size, stored) = (u64::from(size), u64::from(stored));
        if codec.map_or(size != stored, |codec| size > codec.most(stored)) {
            return Err(Refused::Malformed("a block's size"));
        }
        self.blocks.push(Block { at: self.size, stored: self.stored, codec });
        (self.size, self.stored) = (self.size + size, self.stored + stored);
        Ok(())
    }

    /// The number of bytes stored for all the blocks.
    pub fn stored(&self) -> u64 {
        self.stored
    }

    /// Returns the archive that lies at `place` in its source, and whose first block is stored at offset `first`. `engine` is the
    /// version of the engine it states. `scramble` restores its blocks if they are scrambled, and then each must be packed.
    pub fn archive(mut self, engine: String, place: Range<u64>, first: u64, scramble: Option<Arc<dyn Unscramble>>) -> Result<Archive, Refused> {
        if scramble.is_some() && self.blocks.iter().any(|block| block.codec.is_none()) {
            return Err(Refused::unsupported("a scrambled block that is not packed"));
        }
        // Files that overlap, or are not read in the order they are stored, could cost their size many times over to read.
        self.files.sort_by_key(|file| file.at);
        let mut last = 0;
        for file in self.files.iter().filter(|file| file.size > 0) {
            let end = file.at.checked_add(file.size).filter(|&end| file.at >= last && end <= self.size);
            last = end.ok_or(Refused::Malformed("the place of a file"))?;
        }
        first.checked_add(self.stored).ok_or(Refused::Short)?;
        self.blocks.push(Block { at: self.size, stored: self.stored, codec: None });
        self.blocks.iter_mut().for_each(|block| block.stored += first);
        Ok(Archive { engine, place, files: self.files, blocks: self.blocks, scramble, token: Arc::default() })
    }
}
