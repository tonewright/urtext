// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reads Unreal Engine's paks, from Unreal 4.20 on, without the engine. [`Pak::open`] reads a pak's index with the
//! caller's keys. An [`Extractor`] then reads its entries, whole or by range.

#![warn(missing_debug_implementations)]

mod departures;
mod entry;
mod extract;
mod footer;
mod member;
mod pak;

pub use departures::PakDepartures;
pub use entry::Entry;
pub use extract::Extractor;
pub use member::Member;
pub use pak::Pak;
pub use urtext_cursor::Refused;
pub use urtext_fields::Guid;
pub use urtext_index::{All, Keep, KeptNames, Key, Keys, NotAKey};

#[cfg(test)]
mod tests;
