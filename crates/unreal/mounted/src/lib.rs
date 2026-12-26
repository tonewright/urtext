// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Unreal Engine's paks and IoStore containers mounted over each other as the engine mounts them, a file of any of them
//! read by its path.

#![warn(missing_debug_implementations)]

mod archive;
mod mounted;
mod rank;
mod reader;

pub use archive::{archives, Archive};
pub use mounted::Mounted;
pub use reader::{Member, Reader};
pub use urtext_cursor::{Guid, Ranges, Refused};
pub use urtext_iostore::{ChunkId, ChunkKind, PackageId};
pub use urtext_pak::{All, Keep, KeptNames, Key, Keys, NotAKey, PakDepartures};

#[cfg(test)]
mod tests;
