// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt;
use crate::{Entry, Extractor};
use read_at::ReadAt;
use urtext_cursor::{Ranges, Refused};

/// An entry of a pak, read by range through [`Ranges`].
pub struct Member<'a> {
    extractor: &'a mut Extractor,
    source: &'a dyn ReadAt,
    entry: Entry<'a>,
}

impl fmt::Debug for Member<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Member").finish_non_exhaustive()
    }
}

impl<'a> Member<'a> {
    /// Creates a reader of `entry`. `source` holds its pak.
    pub fn new(extractor: &'a mut Extractor, source: &'a dyn ReadAt, entry: Entry<'a>) -> Self {
        Member { extractor, source, entry }
    }
}

impl Ranges for Member<'_> {
    fn len(&self) -> u64 {
        self.entry.size()
    }

    fn range(&mut self, from: u64, len: usize, out: &mut Vec<u8>) -> Result<(), Refused> {
        self.extractor.read_range(self.source, &self.entry, from, len as u64, out)
    }
}
