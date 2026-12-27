// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use read_at::ReadAt;
use urtext_archive::Archive;
use urtext_cursor::Refused;
use urtext_scrambled::ScrambleTables;

/// Reads what the archives in `source` hold, but none of their files. A file is one archive, or any number of scrambled
/// ones.
///
/// Fails with [`Refused::Magic`] for a file of another kind, and with [`Refused::NoKey`] if the game scrambled its archives
/// and `tables` are not the ones it used.
pub fn archives(source: &dyn ReadAt, tables: Option<&ScrambleTables>) -> Result<Vec<Archive>, Refused> {
    match Archive::read(source) {
        Err(Refused::Magic) => urtext_scrambled::archives(source, tables),
        read => Ok(vec![read?]),
    }
}

/// Reads one of the [`archives`] in `source` again, by the offset at which its [place](Archive::place) starts.
pub fn archive(source: &dyn ReadAt, at: u64, tables: Option<&ScrambleTables>) -> Result<Archive, Refused> {
    match if at == 0 { Archive::read(source) } else { Err(Refused::Magic) } {
        Err(Refused::Magic) => urtext_scrambled::archive(source, at, tables),
        read => read,
    }
}
