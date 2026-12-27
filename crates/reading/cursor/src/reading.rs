// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::ffi::CStr;
use std::fmt;
use crate::Refused;

/// Reads bytes in order, and checks each read. Numbers are little-endian unless the name of the read says `be`. Reading
/// past the end fails with [`Refused::Short`].
#[derive(Clone)]
pub struct Cursor<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl fmt::Debug for Cursor<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Cursor").field("at", &self.at).field("len", &self.bytes.len()).finish_non_exhaustive()
    }
}

impl<'a> Cursor<'a> {
    /// Creates a cursor at the start of `bytes`.
    pub fn new(bytes: &'a [u8]) -> Self {
        Cursor { bytes, at: 0 }
    }

    /// The offset of the next read.
    pub fn at(&self) -> usize {
        self.at
    }

    /// The number of bytes left.
    pub fn left(&self) -> usize {
        self.bytes.len() - self.at
    }

    /// Returns the bytes from offset `from` to the next read, or an empty slice if `from` is past it.
    pub fn since(&self, from: usize) -> &'a [u8] {
        self.bytes.get(from..self.at).unwrap_or_default()
    }

    /// Moves to offset `at`. Fails with [`Refused::Short`] past the end.
    pub fn seek(&mut self, at: usize) -> Result<(), Refused> {
        if at > self.bytes.len() {
            return Err(Refused::Short);
        }
        self.at = at;
        Ok(())
    }

    /// Reads the next `n` bytes.
    pub fn take(&mut self, n: usize) -> Result<&'a [u8], Refused> {
        let end = self.at.checked_add(n).filter(|&end| end <= self.bytes.len()).ok_or(Refused::Short)?;
        let taken = &self.bytes[self.at..end];
        self.at = end;
        Ok(taken)
    }

    /// Skips `n` bytes.
    pub fn skip(&mut self, n: usize) -> Result<(), Refused> {
        self.take(n).map(|_| ())
    }

    /// Reads the next `N` bytes as an array.
    pub fn array<const N: usize>(&mut self) -> Result<[u8; N], Refused> {
        Ok(self.take(N)?.try_into().expect("taken whole"))
    }

    /// Skips a list: a count, then that many elements of `size` bytes. Returns the count.
    pub fn list(&mut self, size: usize) -> Result<usize, Refused> {
        Ok(self.elements(size)?.0)
    }

    /// Reads a list: a count, then that many elements of `size` bytes. Returns the count and the elements' bytes.
    pub fn elements(&mut self, size: usize) -> Result<(usize, &'a [u8]), Refused> {
        let count = self.count()?;
        Ok((count, self.take(count.checked_mul(size).ok_or(Refused::Short)?)?))
    }

    /// Moves to the next offset that is a multiple of `to`. Fails with [`Refused::Short`] past the end.
    pub fn align(&mut self, to: usize) -> Result<(), Refused> {
        self.seek(self.at.next_multiple_of(to))
    }

    /// Reads the bytes before the next null, and skips the null. Fails with [`Refused::Short`] if there is none.
    pub fn until_null(&mut self) -> Result<&'a [u8], Refused> {
        let held = CStr::from_bytes_until_nul(&self.bytes[self.at..]).map_err(|_| Refused::Short)?.to_bytes();
        self.at += held.len() + 1;
        Ok(held)
    }

    /// Reads a `u8`.
    pub fn u8(&mut self) -> Result<u8, Refused> {
        Ok(self.take(1)?[0])
    }

    /// Reads a `u16`.
    pub fn u16(&mut self) -> Result<u16, Refused> {
        self.array().map(u16::from_le_bytes)
    }

    /// Reads an `i16`.
    pub fn i16(&mut self) -> Result<i16, Refused> {
        self.array().map(i16::from_le_bytes)
    }

    /// Reads an `f32`.
    pub fn f32(&mut self) -> Result<f32, Refused> {
        self.array().map(f32::from_le_bytes)
    }

    /// Reads a `u32`.
    pub fn u32(&mut self) -> Result<u32, Refused> {
        self.array().map(u32::from_le_bytes)
    }

    /// Reads an `i32`.
    pub fn i32(&mut self) -> Result<i32, Refused> {
        self.array().map(i32::from_le_bytes)
    }

    /// Reads a `u64`.
    pub fn u64(&mut self) -> Result<u64, Refused> {
        self.array().map(u64::from_le_bytes)
    }

    /// Reads an `i64`.
    pub fn i64(&mut self) -> Result<i64, Refused> {
        self.array().map(i64::from_le_bytes)
    }

    /// Reads a big-endian `u16`.
    pub fn be_u16(&mut self) -> Result<u16, Refused> {
        self.array().map(u16::from_be_bytes)
    }

    /// Reads a big-endian `u32`.
    pub fn be_u32(&mut self) -> Result<u32, Refused> {
        self.array().map(u32::from_be_bytes)
    }

    /// Reads a big-endian `u64`.
    pub fn be_u64(&mut self) -> Result<u64, Refused> {
        self.array().map(u64::from_be_bytes)
    }

    /// Reads a count of elements of at least one byte each. Fails with [`Refused::Malformed`] if fewer bytes are left.
    pub fn count(&mut self) -> Result<usize, Refused> {
        let n = self.i32()?;
        self.counted(usize::try_from(n).map_err(|_| Refused::Malformed("a count"))?, 1)
    }

    /// Returns `count`, a number of elements of at least `size` bytes each. Fails with [`Refused::Malformed`] if they take
    /// more bytes than are left.
    pub fn counted(&self, count: usize, size: usize) -> Result<usize, Refused> {
        if count > self.left() / size { Err(Refused::Malformed("a count")) } else { Ok(count) }
    }
}
