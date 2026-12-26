// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt;
use crate::{Entry, Extractor, Pak};
use read_at::ReadAt;
use urtext_cursor::{Ranges, Refused};

/// One entry of a pak, read by range through an extractor.
pub struct Member<'a> {
    extractor: &'a mut Extractor,
    pak: &'a Pak,
    source: &'a dyn ReadAt,
    entry: Entry,
}

impl fmt::Debug for Member<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Member").finish_non_exhaustive()
    }
}

impl<'a> Member<'a> {
    /// `entry` of `pak`, which `source` holds, read through `extractor`.
    pub fn new(extractor: &'a mut Extractor, pak: &'a Pak, source: &'a dyn ReadAt, entry: Entry) -> Self {
        Member { extractor, pak, source, entry }
    }
}

impl Ranges for Member<'_> {
    fn len(&self) -> u64 {
        self.entry.size()
    }

    fn range(&mut self, from: u64, len: usize, out: &mut Vec<u8>) -> Result<(), Refused> {
        self.extractor.read_range(self.pak, self.source, &self.entry, from, len as u64, out)
    }
}
