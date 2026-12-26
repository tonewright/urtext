// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt;
use read_at::ReadAt;
use urtext_cursor::{Ranges, Refused};

use crate::{Chunk, Extractor};

/// A chunk of a container, read by range through [`Ranges`].
pub struct Member<'a, S> {
    extractor: &'a mut Extractor,
    parts: &'a [S],
    chunk: Chunk<'a>,
}

impl<S> fmt::Debug for Member<'_, S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Member").finish_non_exhaustive()
    }
}

impl<'a, S: ReadAt> Member<'a, S> {
    /// Creates a reader of `chunk`. `parts` are the `.ucas` files of its container in order.
    pub fn new(extractor: &'a mut Extractor, parts: &'a [S], chunk: Chunk<'a>) -> Self {
        Member { extractor, parts, chunk }
    }
}

impl<S: ReadAt> Ranges for Member<'_, S> {
    fn len(&self) -> u64 {
        self.chunk.size()
    }

    fn range(&mut self, from: u64, len: usize, out: &mut Vec<u8>) -> Result<(), Refused> {
        self.extractor.read_range(self.parts, self.chunk, from, len as u64, out)
    }
}
