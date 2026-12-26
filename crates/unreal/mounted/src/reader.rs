// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt;
use read_at::ReadAt;
use urtext_cursor::{Ranges, Refused};

/// The buffers and decoders that mounted files are read with. Keep one per thread, as it reuses them.
#[derive(Default)]
pub struct Reader {
    pub(crate) paks: urtext_pak::Extractor,
    pub(crate) containers: urtext_iostore::Extractor,
}

impl fmt::Debug for Reader {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Reader").finish_non_exhaustive()
    }
}

/// A mounted file or chunk, read by range through [`Ranges`].
pub struct Member<'a, S>(pub(crate) Ranged<'a, S>);

impl<S> fmt::Debug for Member<'_, S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Member").finish_non_exhaustive()
    }
}

pub(crate) enum Ranged<'a, S> {
    Pak(urtext_pak::Member<'a>),
    Container(urtext_iostore::Member<'a, S>),
}

impl<S: ReadAt> Ranges for Member<'_, S> {
    fn len(&self) -> u64 {
        match &self.0 {
            Ranged::Pak(member) => member.len(),
            Ranged::Container(member) => member.len(),
        }
    }

    fn range(&mut self, from: u64, len: usize, out: &mut Vec<u8>) -> Result<(), Refused> {
        match &mut self.0 {
            Ranged::Pak(member) => member.range(from, len, out),
            Ranged::Container(member) => member.range(from, len, out),
        }
    }
}
