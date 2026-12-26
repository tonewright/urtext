// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt;
use crate::Refused;
use std::borrow::Cow;

// The engine's own ceiling on a name and on a path.
const LONGEST_NAME: usize = 1024;

/// Bytes read in order as Unreal writes them: little-endian numbers, a boolean in four bytes, a string after its length.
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

    /// Passes a counted list of elements of `size` bytes over, and says how many it held.
    pub fn list(&mut self, size: usize) -> Result<usize, Refused> {
        let count = self.count()?;
        self.skip(count.checked_mul(size).ok_or(Refused::Short)?)?;
        Ok(count)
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
        self.fstring().and_then(short)
    }

    /// [`Cursor::named`], but of a name that may have been written without the null a string ends in, as Unreal 5 writes a
    /// UTF-8 one.
    pub fn named_bare(&mut self) -> Result<Cow<'a, str>, Refused> {
        let from = self.at;
        let Ok(n) = usize::try_from(self.i32()?) else {
            self.at = from;
            return self.named();
        };
        let bytes = self.take(n)?;
        short(narrow(bytes.strip_suffix(&[0]).unwrap_or(bytes)))
    }

    /// The next string: Latin-1 or UTF-8 where its length is positive, UTF-16 where it is negative.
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

    /// The next `length` characters of a name whose length was written before it, of one byte each or, where `wide`, two;
    /// refused past the engine's longest.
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
