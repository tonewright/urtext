// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt;
use std::ops::Range;
use std::sync::Arc;

use read_at::ReadAt;
use urtext_blocks::Codec;
use urtext_cursor::Refused;

use crate::{Member, Unpacker};

/// Restores the stored bytes of a block that a game scrambled after packing it.
pub trait Unscramble: Send + Sync {
    /// Restores `block`, and returns the part of it that the codec packed. Fails if it was not scrambled in this way.
    fn unscramble<'b>(&self, block: &'b mut [u8]) -> Result<&'b [u8], Refused>;
}

/// An opened archive: the files in it by name, without their bytes. [`Entry::open`] reads those.
pub struct Archive {
    pub(crate) engine: String,
    pub(crate) place: Range<u64>,
    pub(crate) files: Vec<File>,
    // In order. The last is empty, and starts where the content ends.
    pub(crate) blocks: Vec<Block>,
    pub(crate) scramble: Option<Arc<dyn Unscramble>>,
    // Tells this archive from every other, for a block of it that is still kept.
    pub(crate) token: Arc<()>,
}

pub(crate) struct File {
    pub(crate) path: String,
    pub(crate) size: u64,
    pub(crate) serialized: bool,
    pub(crate) at: u64,
}

/// A file in an [`Archive`].
#[derive(Clone, Copy)]
pub struct Entry<'a> {
    pub(crate) archive: &'a Archive,
    pub(crate) file: &'a File,
}

pub(crate) struct Block {
    // Where its bytes start in the archive's content.
    pub(crate) at: u64,
    // Where they are stored in the source.
    pub(crate) stored: u64,
    pub(crate) codec: Option<Codec>,
}

impl fmt::Debug for Archive {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Archive").field("engine", &self.engine).field("entries", &self.files.len()).finish_non_exhaustive()
    }
}

impl fmt::Debug for Entry<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Entry").field("path", &self.path()).field("size", &self.size()).finish_non_exhaustive()
    }
}

impl<'a> Entry<'a> {
    /// The file's name, by which other files refer to it.
    pub fn path(&self) -> &'a str {
        &self.file.path
    }

    /// The number of its bytes.
    pub fn size(&self) -> u64 {
        self.file.size
    }

    /// Returns the file to read by range from `source`, which holds the archive.
    ///
    /// An archive packed with LZMA can be one block, which every thread that reads it then decodes and keeps whole.
    pub fn open(self, source: &'a dyn ReadAt, unpacker: &'a mut Unpacker) -> Member<'a> {
        Member { entry: self, source, unpacker }
    }

    /// Whether it is a serialized file, and not the bytes of textures, meshes or sounds.
    pub fn is_serialized(&self) -> bool {
        self.file.serialized
    }
}

impl Archive {
    /// The version of the engine that wrote the archive (`2019.4.41f1`). It is empty if the archive does not state it, and
    /// some games change it.
    pub fn engine(&self) -> &str {
        &self.engine
    }

    /// The offsets in the source where the archive begins and ends. A source may hold many archives.
    pub fn place(&self) -> Range<u64> {
        self.place.clone()
    }

    /// The files, in the order they are stored.
    pub fn entries(&self) -> impl ExactSizeIterator<Item = Entry<'_>> {
        self.files.iter().map(|file| Entry { archive: self, file })
    }

    /// Returns the file numbered `n` among the [entries](Archive::entries).
    pub fn entry(&self, n: usize) -> Option<Entry<'_>> {
        self.files.get(n).map(|file| Entry { archive: self, file })
    }

    /// Returns the file named `path`.
    pub fn find(&self, path: &str) -> Option<Entry<'_>> {
        self.entries().find(|entry| entry.path() == path)
    }

    // Returns the index of the block that holds the byte of the content at `at`.
    pub(crate) fn holding(&self, at: u64) -> usize {
        self.blocks.partition_point(|block| block.at <= at) - 1
    }
}
