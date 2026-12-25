// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Unreal Engine's paks, from 4.20's on, read without the engine: a pak's index and entries, opened with keys the
//! caller brings, and one entry read whole or a range of it.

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
pub use urtext_cursor::{Guid, Refused};
pub use urtext_index::{Keep, Key, Keys, KeptNames};

#[cfg(test)]
mod tests;
