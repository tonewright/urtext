// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::Refused;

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

impl Ranges for &[u8] {
    fn len(&self) -> u64 {
        <[u8]>::len(self) as u64
    }

    fn range(&mut self, from: u64, len: usize, out: &mut Vec<u8>) -> Result<(), Refused> {
        let end = from.checked_add(len as u64).filter(|&end| end <= <[u8]>::len(self) as u64).ok_or(Refused::Short)?;
        out.clear();
        out.extend_from_slice(&self[from as usize..end as usize]);
        Ok(())
    }
}
