// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use read_at::ReadAt;

use crate::{room, Refused};

/// A file that can be read a part at a time, such as an entry of a pak or bytes in memory.
pub trait Ranges {
    /// The size of the file in bytes.
    fn len(&self) -> u64;

    /// Whether the file is empty.
    fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Reads `len` bytes from offset `from` into `out`, replacing its content. Fails with [`Refused::Short`] past the
    /// end.
    fn range(&mut self, from: u64, len: usize, out: &mut Vec<u8>) -> Result<(), Refused>;
}

/// The whole of a source, such as a file on disk or bytes in memory.
impl<S: ReadAt + ?Sized> Ranges for &S {
    fn len(&self) -> u64 {
        ReadAt::len(*self)
    }

    fn range(&mut self, from: u64, len: usize, out: &mut Vec<u8>) -> Result<(), Refused> {
        from.checked_add(len as u64).filter(|&end| end <= ReadAt::len(*self)).ok_or(Refused::Short)?;
        out.truncate(len);
        room(out, len)?;
        Ok(self.read_at(from, out)?)
    }
}
