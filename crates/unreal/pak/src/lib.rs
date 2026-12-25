// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Unreal Engine's paks, from 4.20's on, read without the engine: a pak's index and entries, opened with keys the
//! caller brings, one entry read whole or a range of it, and several paks mounted over each other as the engine mounts
//! them.

mod departures;
mod entry;
mod extract;
mod footer;
mod key;
mod member;
mod mounted;
mod pak;

pub use departures::Departures;
pub use entry::Entry;
pub use extract::Extractor;
pub use key::{Key, Keys};
pub use member::Member;
pub use mounted::{rank, Mounted, Rank};
pub use pak::{Keep, Names, Pak};
pub use urtext_cursor::{Guid, Refused};

#[cfg(test)]
mod tests;
