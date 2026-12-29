// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Mounts Unreal Engine's paks and IoStore containers over each other, as the engine does, and reads their files by
//! path.

#![warn(missing_debug_implementations)]

mod archive;
mod mounted;
mod rank;
mod reader;

pub use archive::{archives, is_archive, Archive};
pub use mounted::Mounted;
pub use reader::{Member, Reader};
pub use urtext_cursor::{safe_path, Ranges, Refused};
pub use urtext_ids::{ChunkId, ChunkKind, PackageId};
pub use urtext_index::{All, Keep, KeptNames, Key, Keys, NotAKey};
pub use urtext_pak::PakDepartures;

#[cfg(test)]
mod tests;
