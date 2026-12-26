// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt;
use crate::Refused;
use std::borrow::Cow;

// The engine's own limit on the characters of a name and of a path.
const LONGEST_NAME: usize = 1024;

/// Reads bytes in order, as the engine's `FArchive` writes them: numbers are little-endian, a boolean takes four bytes,
/// and a string follows its length. Reading past the end fails with [`Refused::Short`].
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

    fn array<const N: usize>(&mut self) -> Result<[u8; N], Refused> {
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

    /// Reads the 16 bytes of a GUID.
    pub fn guid(&mut self) -> Result<[u8; 16], Refused> {
        self.array()
    }

    /// Reads a boolean of four bytes. Fails with [`Refused::Layout`] if it is neither 0 nor 1.
    pub fn bool(&mut self) -> Result<bool, Refused> {
        match self.u32()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(Refused::Layout("a boolean")),
        }
    }

    /// Reads a count of elements of at least one byte each. Fails with [`Refused::Layout`] if fewer bytes are left.
    pub fn count(&mut self) -> Result<usize, Refused> {
        let n = self.i32()?;
        usize::try_from(n).ok().filter(|&n| n <= self.bytes.len() - self.at).ok_or(Refused::Layout("a count"))
    }

    /// Reads a string that is a name or a path. Fails with [`Refused::Layout`] past the engine's limit of 1,024
    /// characters: a name is stored once and used many times, so a longer one could take far more memory than its file.
    pub fn named(&mut self) -> Result<Cow<'a, str>, Refused> {
        self.fstring().and_then(short)
    }

    /// Reads a name as [`Cursor::named`] does, but accepts one without the null that ends other strings. Unreal 5
    /// writes some UTF-8 names so.
    pub fn named_bare(&mut self) -> Result<Cow<'a, str>, Refused> {
        let from = self.at;
        let Ok(n) = usize::try_from(self.i32()?) else {
            self.at = from;
            return self.named();
        };
        let bytes = self.take(n)?;
        short(narrow(bytes.strip_suffix(&[0]).unwrap_or(bytes)))
    }

    /// Reads an `FString`. A positive length counts bytes of UTF-8 or Latin-1; a negative one counts units of UTF-16.
    /// The null at the end is dropped.
    pub fn fstring(&mut self) -> Result<Cow<'a, str>, Refused> {
        let n = self.i32()?;
        if n >= 0 {
            let bytes = self.take(n as usize)?;
            return Ok(narrow(bytes.split_last().map_or(&[][..], |(_, text)| text)));
        }
        let units = n.unsigned_abs() as usize;
        let bytes = self.take(units.checked_mul(2).ok_or(Refused::Short)?)?;
        Ok(wide(bytes.split_last_chunk::<2>().map_or(&[][..], |(text, _)| text)))
    }

    /// Reads a name whose `length` in characters is already known: UTF-16 if `wide_` is set, otherwise one byte each.
    /// Fails with [`Refused::Layout`] past the engine's limit of 1,024 characters.
    pub fn text(&mut self, length: u16, wide_: bool) -> Result<Cow<'a, str>, Refused> {
        let length = usize::from(length);
        if length > LONGEST_NAME {
            return Err(Refused::Layout("a name's length"));
        }
        Ok(if wide_ { wide(self.take(2 * length)?) } else { narrow(self.take(length)?) })
    }
}

fn short(name: Cow<'_, str>) -> Result<Cow<'_, str>, Refused> {
    if name.len() <= LONGEST_NAME || name.chars().count() <= LONGEST_NAME { Ok(name) } else { Err(Refused::Layout("a name's length")) }
}

fn narrow(text: &[u8]) -> Cow<'_, str> {
    match std::str::from_utf8(text) {
        Ok(text) => Cow::Borrowed(text),
        Err(_) => Cow::Owned(text.iter().map(|&b| b as char).collect()),
    }
}

fn wide(text: &[u8]) -> Cow<'static, str> {
    let units: Vec<u16> = text.as_chunks::<2>().0.iter().map(|unit| u16::from_le_bytes(*unit)).collect();
    Cow::Owned(String::from_utf16_lossy(&units))
}
