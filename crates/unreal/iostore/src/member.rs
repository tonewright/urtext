// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use read_at::ReadAt;
use urtext_cursor::{Ranges, Refused};

use crate::{Chunk, Extractor};

/// One chunk of a container, read by range through an extractor.
pub struct Member<'a, S> {
    extractor: &'a mut Extractor,
    parts: &'a [S],
    chunk: Chunk<'a>,
}

impl<'a, S: ReadAt> Member<'a, S> {
    /// `chunk`, whose container's `.ucas` files are `parts`, read through `extractor`.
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
