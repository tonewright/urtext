// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use read_at::ReadAt;
use urtext_mounted::{Mounted, Ranges, Reader, Refused};

/// A file beside a package's own, read once a payload in it is asked for, and no more of it than is.
pub(crate) struct Apart<'w> {
    end: &'static str,
    bytes: &'w mut Vec<u8>,
    held: Held,
}

#[derive(Clone, Copy, PartialEq)]
enum Held {
    Unread,
    Missing,
    Whole,
    Part(u64, u64),
}

impl<'w> Apart<'w> {
    pub(crate) fn new(end: &'static str, bytes: &'w mut Vec<u8>) -> Self {
        Apart { end, bytes, held: Held::Unread }
    }

    /// The `len` bytes of it from `offset`; none where there is no such file beside the package at `path`.
    pub(crate) fn at<S: ReadAt>(&mut self, files: &Mounted<S>, path: &mut String, reader: &mut Reader, offset: u64, len: u64) -> Result<Option<&[u8]>, Refused> {
        let asked = Held::Part(offset, len);
        if !matches!(self.held, Held::Missing | Held::Whole) && self.held != asked {
            self.held = Held::Unread;
            self.held = match files.member(beside(path, self.end), reader)? {
                None => Held::Missing,
                // Most of it asked for is as good as all: the rest is asked for next, and lies in the same blocks.
                Some(mut member) if member.len() / 2 <= len => {
                    member.range(0, usize::try_from(member.len()).map_err(|_| Refused::Short)?, self.bytes)?;
                    Held::Whole
                }
                Some(mut member) => {
                    member.range(offset, usize::try_from(len).map_err(|_| Refused::Short)?, self.bytes)?;
                    asked
                }
            };
        }
        match self.held {
            Held::Whole => part(self.bytes, offset, len).map(Some),
            Held::Part(..) => Ok(Some(self.bytes)),
            Held::Unread | Held::Missing => Ok(None),
        }
    }
}

/// The `len` bytes of `held` from `offset`.
pub(crate) fn part(held: &[u8], offset: u64, len: u64) -> Result<&[u8], Refused> {
    let end = offset.checked_add(len).ok_or(Refused::Short)?;
    held.get(offset as usize..end as usize).ok_or(Refused::Short)
}

/// The path of the file beside the one at `path` whose extension is `end`, spelled in its place.
pub(crate) fn beside<'p>(path: &'p mut String, end: &str) -> &'p str {
    let stem = path.rfind('.').unwrap_or(path.len());
    path.truncate(stem);
    path.push_str(end);
    path
}
