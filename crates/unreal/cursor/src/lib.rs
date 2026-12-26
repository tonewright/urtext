// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What every reader of Unreal's files stands on: how the engine writes a number, a string and a count, a file read by
//! range, and why a file is not read.

#![warn(missing_debug_implementations)]

mod reading;
mod ranges;

pub use reading::Cursor;
pub use ranges::Ranges;

use std::borrow::Cow;
use std::fmt;

/// A GUID, as the engine writes one: an object's own, or what a pak or a container names its key by, all zero where that is
/// its game's main key.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Guid(pub [u8; 16]);

impl Guid {
    /// Spelled as key lists name it: its four little-endian words in upper-case hex.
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

/// Why a file is not read.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Refused {
    /// It ends before what it states does.
    Short,
    /// It is not the kind of file it was read as.
    Magic,
    /// A version this reader does not know, of a pak, a container or a package.
    Version(u32),
    /// None of the keys brought opens the pak or container that names its key by this GUID.
    NoKey(Guid),
    /// The key that opened an index's first block does not open the rest.
    WrongKey,
    /// A compression this reader does not decode, by the name its container gives it.
    Compression(String),
    /// A compressed block that does not decode.
    Corrupt,
    /// A field that cannot hold what it states, by what it is: the file is damaged, or its engine writes it another way.
    Layout(&'static str),
    /// Something this reader knows of and does not read, by what it is.
    Unsupported(Cow<'static, str>),
    /// A class or a struct the game's mappings do not hold, by its name.
    Unmapped(String),
    /// A container's package, whose classes only the game's global container (`global.utoc`) names, where none is mounted.
    NoScripts,
    /// A package whose properties need the game's mappings to read.
    Unversioned,
    /// What the releases that could have cooked its package write differently, where nothing says which did: stating the
    /// engine's version may settle it.
    Unsure,
    /// A virtual texture, whose tiles this reader does not read.
    Virtual,
    /// The source failed to read.
    Io(std::io::ErrorKind),
}

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Refused::Short => f.write_str("it ends before what it states"),
            Refused::Magic => f.write_str("it is not an Unreal file of this kind"),
            Refused::Version(version) => write!(f, "version {version} is not read"),
            Refused::NoKey(guid) => write!(f, "none of the keys opens it; it names its key {guid}"),
            Refused::WrongKey => f.write_str("the key does not open it"),
            Refused::Compression(name) => write!(f, "{name} compression is not read"),
            Refused::Corrupt => f.write_str("a block does not decompress"),
            Refused::Layout(what) => write!(f, "{what} is malformed"),
            Refused::Unsupported(what) => write!(f, "{what} is not read yet"),
            Refused::Unmapped(name) => write!(f, "the mappings do not hold {name}"),
            Refused::NoScripts => f.write_str("the game's global container, global.utoc, is not mounted, and it alone names the classes"),
            Refused::Unversioned => f.write_str("its properties need the game's mappings"),
            Refused::Unsure => f.write_str("releases that could have written it write this differently, and nothing says which did"),
            Refused::Virtual => f.write_str("a virtual texture is not read"),
            Refused::Io(kind) => write!(f, "{kind}"),
        }
    }
}

impl std::error::Error for Refused {}

impl Refused {
    /// [`Refused::Unsupported`], of `what`.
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
