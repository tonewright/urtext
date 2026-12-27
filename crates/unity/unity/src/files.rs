// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reads single files: the archives in one, and what a serialized file holds.

use read_at::{Ahead, ReadAt};
use urtext_scrambled::ScrambleTables;

pub use urtext_archive::{Archive, Contents, Entry, Member, Unpacker};
pub use urtext_cursor::{safe_path, Ranges};
pub use urtext_serialized::{Object, SerializedFile};

use crate::Refused;

// A game has archives by the hundred thousand, most of a few KB, and only the start of each is read. Smaller windows cost more
// calls, and larger ones more bytes.
pub(crate) const WINDOW: usize = 64 << 10;

/// Reads what the archives in `source` hold, but none of their files. A file is one archive, or any number of scrambled
/// ones.
///
/// Fails with [`Refused::Magic`] for a file of another kind, and with [`Refused::NoKey`] if the game scrambled its archives
/// and `tables` are not the ones it used.
pub fn archives(source: &dyn ReadAt, tables: Option<&ScrambleTables>, unpacker: &mut Unpacker) -> Result<Vec<Archive>, Refused> {
    let mut all = Vec::new();
    each_archive(&Ahead::new(source, WINDOW), tables, unpacker, &mut |archive, _| {
        all.push(archive);
        Ok(())
    })?;
    Ok(all)
}

pub(crate) fn each_archive(source: &dyn ReadAt, tables: Option<&ScrambleTables>, unpacker: &mut Unpacker, take: &mut dyn FnMut(Archive, &mut Unpacker) -> Result<(), Refused>) -> Result<(), Refused> {
    match Archive::read(source, unpacker) {
        Err(Refused::Magic) => urtext_scrambled::archives(source, tables, unpacker, take),
        read => take(read?, unpacker),
    }
}

// Returns the one whose place starts at `at`.
pub(crate) fn archive(source: &dyn ReadAt, at: u64, tables: Option<&ScrambleTables>, unpacker: &mut Unpacker) -> Result<Archive, Refused> {
    match if at == 0 { Archive::read(source, unpacker) } else { Err(Refused::Magic) } {
        Err(Refused::Magic) => urtext_scrambled::archive(source, at, tables, unpacker),
        read => read,
    }
}
