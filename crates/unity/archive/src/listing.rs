// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::sync::Arc;

use urtext_blocks::Codec;
use urtext_cursor::Refused;

use crate::archive::{Archive, Block, Entry};

/// Restores the stored bytes of a block that a game scrambled after packing it.
pub trait Unscramble: Send + Sync {
    /// Restores `block`, and returns the part of it that the codec packed. Fails if it was not scrambled in this way.
    fn unscramble<'b>(&self, block: &'b mut [u8]) -> Result<&'b [u8], Refused>;
}

/// What an archive's list states, as its reader finds it. It becomes an [`Archive`] once all of it adds up, and fails
/// with [`Refused::Malformed`] where it cannot.
#[derive(Debug, Default)]
pub struct Listing {
    entries: Vec<Entry>,
    blocks: Vec<Block>,
    size: u64,
    stored: u64,
}

impl Listing {
    /// Adds a file: its name, the offset of its first byte in the archive's content, its size, and whether it is a
    /// serialized file.
    pub fn entry(&mut self, path: &[u8], at: u64, size: u64, serialized: bool) -> Result<(), Refused> {
        let path = std::str::from_utf8(path).map_err(|_| Refused::Malformed("the name of a file"))?.to_string();
        self.entries.push(Entry { path, size, serialized, at });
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

    /// Returns the archive whose first block is stored at offset `first`. `engine` is the version of the engine it
    /// states. `scramble` restores its blocks if they are scrambled, and then each must be packed.
    pub fn archive(mut self, engine: String, first: u64, scramble: Option<Arc<dyn Unscramble>>) -> Result<Archive, Refused> {
        if scramble.is_some() && self.blocks.iter().any(|block| block.codec.is_none()) {
            return Err(Refused::unsupported("a scrambled block that is not packed"));
        }
        let mut room = self.size;
        for entry in &self.entries {
            entry.at.checked_add(entry.size).filter(|&end| end <= self.size).ok_or(Refused::Malformed("the place of a file"))?;
            // Files that overlap could cost their size many times over to read.
            room = room.checked_sub(entry.size).ok_or(Refused::Malformed("the size of the files"))?;
        }
        first.checked_add(self.stored).ok_or(Refused::Short)?;
        self.blocks.push(Block { at: self.size, stored: self.stored, codec: None });
        self.blocks.iter_mut().for_each(|block| block.stored += first);
        Ok(Archive { engine, entries: self.entries, blocks: self.blocks, scramble })
    }
}
