// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::Refused;
use std::borrow::Cow;

// The engine's own ceiling on a name and on a path.
const LONGEST_NAME: usize = 1024;

/// Bytes read in order as Unreal writes them: little-endian numbers, a boolean in four bytes, a string after its length.
pub struct Cursor<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Cursor<'a> {
    /// Reads `bytes` from their start.
    pub fn new(bytes: &'a [u8]) -> Self {
        Cursor { bytes, at: 0 }
    }

    /// Where the next read begins.
    pub fn at(&self) -> usize {
        self.at
    }

    /// How many bytes are left.
    pub fn left(&self) -> usize {
        self.bytes.len() - self.at
    }

    /// The bytes from `from` to where the next read begins; none where `from` is past it.
    pub fn since(&self, from: usize) -> &'a [u8] {
        self.bytes.get(from..self.at).unwrap_or_default()
    }

    /// Goes to `at`, refused past the end.
    pub fn seek(&mut self, at: usize) -> Result<(), Refused> {
        if at > self.bytes.len() {
            return Err(Refused::Short);
        }
        self.at = at;
        Ok(())
    }

    /// The next `n` bytes.
    pub fn take(&mut self, n: usize) -> Result<&'a [u8], Refused> {
        let end = self.at.checked_add(n).filter(|&end| end <= self.bytes.len()).ok_or(Refused::Short)?;
        let taken = &self.bytes[self.at..end];
        self.at = end;
        Ok(taken)
    }

    /// Passes `n` bytes over.
    pub fn skip(&mut self, n: usize) -> Result<(), Refused> {
        self.take(n).map(|_| ())
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N], Refused> {
        Ok(self.take(N)?.try_into().expect("taken whole"))
    }

    /// The next number.
    pub fn u8(&mut self) -> Result<u8, Refused> {
        Ok(self.take(1)?[0])
    }

    /// The next number.
    pub fn u16(&mut self) -> Result<u16, Refused> {
        self.array().map(u16::from_le_bytes)
    }

    /// The next number.
    pub fn i16(&mut self) -> Result<i16, Refused> {
        self.array().map(i16::from_le_bytes)
    }

    /// The next number.
    pub fn f32(&mut self) -> Result<f32, Refused> {
        self.array().map(f32::from_le_bytes)
    }

    /// The next number.
    pub fn u32(&mut self) -> Result<u32, Refused> {
        self.array().map(u32::from_le_bytes)
    }

    /// The next number.
    pub fn i32(&mut self) -> Result<i32, Refused> {
        self.array().map(i32::from_le_bytes)
    }

    /// The next number.
    pub fn u64(&mut self) -> Result<u64, Refused> {
        self.array().map(u64::from_le_bytes)
    }

    /// The next number.
    pub fn i64(&mut self) -> Result<i64, Refused> {
        self.array().map(i64::from_le_bytes)
    }

    /// The next 16 bytes.
    pub fn guid(&mut self) -> Result<[u8; 16], Refused> {
        self.array()
    }

    /// The next boolean, refused where it is neither 0 nor 1.
    pub fn bool(&mut self) -> Result<bool, Refused> {
        match self.u32()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(Refused::Layout("a boolean")),
        }
    }

    /// The next count of things of a byte or more each, refused where fewer bytes are left.
    pub fn count(&mut self) -> Result<usize, Refused> {
        let n = self.i32()?;
        usize::try_from(n).ok().filter(|&n| n <= self.bytes.len() - self.at).ok_or(Refused::Layout("a count"))
    }

    /// The next string where it is a name or a path, refused past the engine's longest: one is told once and named by
    /// many, so its length would multiply.
    pub fn named(&mut self) -> Result<Cow<'a, str>, Refused> {
        self.fstring().and_then(|name| if name.len() <= LONGEST_NAME || name.chars().count() <= LONGEST_NAME { Ok(name) } else { Err(Refused::Layout("a name's length")) })
    }

    /// The next string: Latin-1 or UTF-8 where its length is positive, UTF-16 where it is negative.
    pub fn fstring(&mut self) -> Result<Cow<'a, str>, Refused> {
        let n = self.i32()?;
        if n >= 0 {
            let bytes = self.take(n as usize)?;
            let text = bytes.split_last().map_or(&[][..], |(_, text)| text);
            return Ok(match std::str::from_utf8(text) {
                Ok(text) => Cow::Borrowed(text),
                Err(_) => Cow::Owned(text.iter().map(|&b| b as char).collect()),
            });
        }
        let units = n.unsigned_abs() as usize;
        let bytes = self.take(units.checked_mul(2).ok_or(Refused::Short)?)?;
        let wide: Vec<u16> = bytes.as_chunks::<2>().0.iter().map(|unit| u16::from_le_bytes(*unit)).collect();
        Ok(Cow::Owned(String::from_utf16_lossy(wide.split_last().map_or(&[][..], |(_, text)| text))))
    }
}
