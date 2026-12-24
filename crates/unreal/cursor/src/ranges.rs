// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::Refused;

/// A file read by range: the bytes of an entry of a pak, or of memory.
pub trait Ranges {
    /// How many bytes it holds.
    fn len(&self) -> u64;

    /// Whether it holds none.
    fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The `len` bytes from `from` into `out`.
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
