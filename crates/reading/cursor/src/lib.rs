// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the readers of every engine's files share: a [`Cursor`] over bytes in memory, [`Ranges`] for files read a part
//! at a time, [`room`] for what they are read into, [`Once`] for what is read when it is first asked for, [`partition`] for
//! a search in sorted rows, [`Refused`], the reasons a file is not read, [`half`] for floats of two bytes, [`unhex`] for the keys a caller spells, and [`safe_path`] for
//! the files a caller writes.

#![warn(missing_debug_implementations)]

mod half;
mod hex;
mod inside;
mod once;
mod partition;
mod ranges;
mod reading;
mod room;

pub use half::half;
pub use hex::unhex;
pub use inside::safe_path;
pub use once::Once;
pub use partition::partition;
pub use ranges::Ranges;
pub use reading::Cursor;
pub use room::{reserve, room};

use std::borrow::Cow;
use std::fmt;

/// The reason a file was not read.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Refused {
    /// The file ends before the data it states.
    Short,
    /// The file is not of the kind it was read as.
    Magic,
    /// The file is of a version that this library does not know.
    Version(u32),
    /// No key of the caller's opens the file. The text is the file's name for the key it needs, if it has one.
    NoKey(Option<String>),
    /// The key that opened the first block of an index does not open the rest.
    WrongKey,
    /// A compression that this library does not decode, by the name its container gives it.
    Compression(String),
    /// A compressed block does not decode.
    Corrupt,
    /// The field that the text names is malformed: the file is damaged, or its engine writes the field another way.
    Malformed(&'static str),
    /// Something this library recognises but does not read, named by the text.
    Unsupported(Cow<'static, str>),
    /// The file does not say how its objects are laid out, and the caller gave nothing that does.
    NoLayouts,
    /// What says how the objects are laid out lacks the type of this name.
    NoLayoutOf(String),
    /// Another file of the game, which the text names, must be opened too.
    Missing(Cow<'static, str>),
    /// The file does not tell which engine release wrote it, and those that could have write this data differently.
    /// Stating the engine's version may help.
    Unsure,
    /// The source failed to read.
    Io(std::io::ErrorKind),
}

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Refused::Short => f.write_str("the file ends too early"),
            Refused::Magic => f.write_str("this is not a file of the expected kind"),
            Refused::Version(version) => write!(f, "version {version} is not supported"),
            Refused::NoKey(Some(name)) => write!(f, "no key fits; the file asks for the key named {name}"),
            Refused::NoKey(None) => f.write_str("no key fits"),
            Refused::WrongKey => f.write_str("the key opens only part of the index"),
            Refused::Compression(name) => write!(f, "{name} compression is not supported"),
            Refused::Corrupt => f.write_str("a compressed block is damaged"),
            Refused::Malformed(what) => write!(f, "{what} is malformed"),
            Refused::Unsupported(what) => write!(f, "{what} is not supported"),
            Refused::NoLayouts => f.write_str("the file does not say how its objects are laid out, and nothing was given that does"),
            Refused::NoLayoutOf(name) => write!(f, "the layout of {name} is not known"),
            Refused::Missing(what) => write!(f, "{what} must be opened too"),
            Refused::Unsure => f.write_str("the engine version is needed: the file does not tell it, and versions that fit store this data differently"),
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
