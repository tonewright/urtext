// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What all readers of Unreal's files share: a [`Cursor`] that reads numbers and strings as the engine writes them,
//! [`Ranges`] for files read a part at a time, and [`Refused`], the reasons a file is not read.

#![warn(missing_debug_implementations)]

mod reading;
mod ranges;

pub use reading::Cursor;
pub use ranges::Ranges;

use std::borrow::Cow;
use std::fmt;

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

/// The reason a file was not read.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Refused {
    /// The file ends before the data it states.
    Short,
    /// The file is not of the kind it was read as.
    Magic,
    /// The pak, container or package is of a version that this library does not know.
    Version(u32),
    /// No key of the caller's opens the pak or container. The GUID is its name for the key it needs.
    NoKey(Guid),
    /// The key that opened the first block of an index does not open the rest.
    WrongKey,
    /// A compression that this library does not decode, by the name its container gives it.
    Compression(String),
    /// A compressed block does not decode.
    Corrupt,
    /// The field that the text names is malformed: the file is damaged, or its engine writes the field another way.
    Layout(&'static str),
    /// Something this library recognises but does not read, named by the text.
    Unsupported(Cow<'static, str>),
    /// The game's mappings lack the class or struct of this name.
    Unmapped(String),
    /// The game's global container (`global.utoc`), which names the classes of all containers' packages, is not
    /// mounted.
    NoScripts,
    /// The package was cooked without property names, and no mappings were given.
    Unversioned,
    /// The engine releases that could have cooked the package write this data differently, and nothing in it tells them
    /// apart. Stating the engine's version may help.
    Unsure,
    /// The texture is a virtual texture, whose tiles are not read.
    Virtual,
    /// The source failed to read.
    Io(std::io::ErrorKind),
}

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Refused::Short => f.write_str("the file ends too early"),
            Refused::Magic => f.write_str("this is not an Unreal file of the expected kind"),
            Refused::Version(version) => write!(f, "version {version} is not supported"),
            Refused::NoKey(guid) => write!(f, "no key fits; the file asks for the key named {guid}"),
            Refused::WrongKey => f.write_str("the key opens only part of the index"),
            Refused::Compression(name) => write!(f, "{name} compression is not supported"),
            Refused::Corrupt => f.write_str("a compressed block is damaged"),
            Refused::Layout(what) => write!(f, "{what} is malformed"),
            Refused::Unsupported(what) => write!(f, "{what} is not supported"),
            Refused::Unmapped(name) => write!(f, "the mappings do not contain {name}"),
            Refused::NoScripts => f.write_str("the game's global container (global.utoc) is not mounted, so classes have no names"),
            Refused::Unversioned => f.write_str("the game's mappings are needed to read this package's properties"),
            Refused::Unsure => f.write_str("the engine version is needed: several versions fit this package, and they store this data differently"),
            Refused::Virtual => f.write_str("virtual textures are not supported"),
            Refused::Io(kind) => write!(f, "{kind}"),
        }
    }
}

impl std::error::Error for Refused {}

impl Refused {
    /// Creates a [`Refused::Unsupported`] that names `what`.
    pub const fn unsupported(what: &'static str) -> Refused {
        Refused::Unsupported(Cow::Borrowed(what))
    }
}

impl From<std::io::Error> for Refused {
    fn from(error: std::io::Error) -> Self {
        Refused::Io(error.kind())
    }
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
