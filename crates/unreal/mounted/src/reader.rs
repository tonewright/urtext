// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use read_at::ReadAt;
use urtext_cursor::{Ranges, Refused};

/// What reads mounted files, keeping its buffers and its decoders from one to the next: one a worker.
#[derive(Default)]
pub struct Reader {
    pub(crate) paks: urtext_pak::Extractor,
    pub(crate) containers: urtext_iostore::Extractor,
}

/// One mounted file, read by range.
pub struct Member<'a, S>(pub(crate) Ranged<'a, S>);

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
