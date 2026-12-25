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
pub enum Member<'a, S> {
    /// An entry of a pak.
    Pak(urtext_pak::Member<'a>),
    /// A chunk of a container.
    Container(urtext_iostore::Member<'a, S>),
}

impl<S: ReadAt> Ranges for Member<'_, S> {
    fn len(&self) -> u64 {
        match self {
            Member::Pak(member) => member.len(),
            Member::Container(member) => member.len(),
        }
    }

    fn range(&mut self, from: u64, len: usize, out: &mut Vec<u8>) -> Result<(), Refused> {
        match self {
            Member::Pak(member) => member.range(from, len, out),
            Member::Container(member) => member.range(from, len, out),
        }
    }
}
