// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Unreal Engine's strings, booleans and GUIDs, as its `FArchive` writes them.

#![warn(missing_debug_implementations)]

use std::borrow::Cow;
use std::fmt;

use urtext_cursor::{Cursor, Refused};

/// The engine's own limit on the characters of a name and of a path.
pub const LONGEST_NAME: usize = 1024;

/// The most bytes of a name or a path within that limit, as a character takes up to three.
pub const LONGEST_NAME_BYTES: usize = 3 * LONGEST_NAME;

/// A GUID, as the engine writes one. Paks and containers name their encryption key by a GUID, which is all zeros for
/// the game's main key.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Guid(pub [u8; 16]);

impl Guid {
    /// Returns the GUID as lists of keys write it: its four little-endian words in upper-case hexadecimal.
    pub fn spelled(&self) -> String {
        self.0.as_chunks::<4>().0.iter().map(|word| format!("{:08X}", u32::from_le_bytes(*word))).collect()
    }
}

impl fmt::Display for Guid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.spelled())
    }
}

impl fmt::Debug for Guid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.spelled())
    }
}

/// Reads strings, booleans and GUIDs from a [`Cursor`].
pub trait Fields<'a> {
    /// Reads a GUID.
    fn guid(&mut self) -> Result<Guid, Refused>;

    /// Reads a boolean of four bytes. Fails with [`Refused::Malformed`] if it is neither 0 nor 1.
    fn bool(&mut self) -> Result<bool, Refused>;

    /// Reads a string that is a name or a path. Fails with [`Refused::Malformed`] past the engine's limit of 1,024
    /// characters: a name is stored once and used many times, so a longer one could take far more memory than its file.
    fn named(&mut self) -> Result<Cow<'a, str>, Refused>;

    /// Reads a name as [`Fields::named`] does, but accepts one without the null that ends other strings. Unreal 5
    /// writes some UTF-8 names so.
    fn named_bare(&mut self) -> Result<Cow<'a, str>, Refused>;

    /// Reads an `FString`. A positive length counts bytes of UTF-8 or Latin-1; a negative one counts units of UTF-16.
    /// The null at the end is dropped.
    fn fstring(&mut self) -> Result<Cow<'a, str>, Refused>;

    /// Reads a name whose `length` in characters is already known: UTF-16 if `in_utf16` is set, otherwise one byte each.
    /// Fails with [`Refused::Malformed`] past the engine's limit of 1,024 characters.
    fn text(&mut self, length: u16, in_utf16: bool) -> Result<Cow<'a, str>, Refused>;
}

impl<'a> Fields<'a> for Cursor<'a> {
    fn guid(&mut self) -> Result<Guid, Refused> {
        self.array().map(Guid)
    }

    fn bool(&mut self) -> Result<bool, Refused> {
        match self.u32()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(Refused::Malformed("a boolean")),
        }
    }

    fn named(&mut self) -> Result<Cow<'a, str>, Refused> {
        self.fstring().and_then(short)
    }

    fn named_bare(&mut self) -> Result<Cow<'a, str>, Refused> {
        let from = self.at();
        let Ok(n) = usize::try_from(self.i32()?) else {
            self.seek(from)?;
            return self.named();
        };
        let bytes = self.take(n)?;
        short(narrow(bytes.strip_suffix(&[0]).unwrap_or(bytes)))
    }

    fn fstring(&mut self) -> Result<Cow<'a, str>, Refused> {
        let n = self.i32()?;
        if n >= 0 {
            let bytes = self.take(n as usize)?;
            return Ok(narrow(bytes.split_last().map_or(&[][..], |(_, text)| text)));
        }
        let units = n.unsigned_abs() as usize;
        let bytes = self.take(units.checked_mul(2).ok_or(Refused::Short)?)?;
        Ok(wide(bytes.split_last_chunk::<2>().map_or(&[][..], |(text, _)| text)))
    }

    fn text(&mut self, length: u16, in_utf16: bool) -> Result<Cow<'a, str>, Refused> {
        let length = usize::from(length);
        if length > LONGEST_NAME {
            return Err(Refused::Malformed("a name's length"));
        }
        Ok(if in_utf16 { wide(self.take(2 * length)?) } else { narrow(self.take(length)?) })
    }
}

fn short(name: Cow<'_, str>) -> Result<Cow<'_, str>, Refused> {
    if name.len() <= LONGEST_NAME || name.chars().count() <= LONGEST_NAME { Ok(name) } else { Err(Refused::Malformed("a name's length")) }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_guid_is_spelled_as_key_lists_name_it() {
        let guid = Guid([1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16]);
        assert_eq!(guid.spelled(), "04030201080706050C0B0A09100F0E0D");
    }

    #[test]
    fn a_string_is_read_by_its_lengths_sign_and_one_past_the_bytes_is_refused() {
        let read = |bytes: &[u8]| Cursor::new(bytes).fstring().map(|text| text.into_owned());
        assert_eq!(read(&[3, 0, 0, 0, b'a', b'b', 0]), Ok("ab".to_string()));
        assert_eq!(read(&[0xfe, 0xff, 0xff, 0xff, 0xe9, 0, 0, 0]), Ok("é".to_string()));
        assert_eq!(read(&[0, 0, 0, 0]), Ok(String::new()));
        assert_eq!([read(&[9, 0, 0, 0, b'a']), read(&i32::MIN.to_le_bytes())], [Err(Refused::Short), Err(Refused::Short)]);
    }
}
