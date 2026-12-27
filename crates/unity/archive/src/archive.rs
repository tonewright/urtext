// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt;
use std::sync::Arc;

use urtext_blocks::Codec;

use crate::Unscramble;

/// An opened archive: the files in it by name, without their bytes. [`Contents`](crate::Contents) reads those.
pub struct Archive {
    pub(crate) engine: String,
    pub(crate) entries: Vec<Entry>,
    // In order. The last is empty, and starts where the content ends.
    pub(crate) blocks: Vec<Block>,
    pub(crate) scramble: Option<Arc<dyn Unscramble>>,
}

/// A file in an archive.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Entry {
    /// The file's name, by which other files refer to it.
    pub path: String,
    /// The number of its bytes.
    pub size: u64,
    /// Whether it is a serialized file, and not the bytes of textures, meshes or sounds.
    pub serialized: bool,
    pub(crate) at: u64,
}

#[derive(Debug)]
pub(crate) struct Block {
    // Where its bytes start in the archive's content.
    pub(crate) at: u64,
    // Where they are stored in the source.
    pub(crate) stored: u64,
    pub(crate) codec: Option<Codec>,
}

impl fmt::Debug for Archive {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Archive").field("engine", &self.engine).field("entries", &self.entries.len()).finish_non_exhaustive()
    }
}

impl Archive {
    /// The version of the engine that wrote the archive (`2019.4.41f1`), if the archive states it and the game did not change
    /// it.
    pub fn engine(&self) -> &str {
        &self.engine
    }

    /// The files, in the order the archive lists them.
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// Returns the file named `path`.
    pub fn find(&self, path: &str) -> Option<&Entry> {
        self.entries.iter().find(|entry| entry.path == path)
    }

    // Returns the index of the block that holds the byte of the content at `at`.
    pub(crate) fn holding(&self, at: u64) -> usize {
        self.blocks.partition_point(|block| block.at <= at) - 1
    }

    pub(crate) fn blocks(&self) -> &[Block] {
        &self.blocks
    }

    // The size of the content.
    pub(crate) fn len(&self) -> u64 {
        self.blocks[self.blocks.len() - 1].at
    }
}
