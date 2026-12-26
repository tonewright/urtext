// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Mounts Unreal Engine's paks and IoStore containers over each other, as the engine does, and reads their files by
//! path.

#![warn(missing_debug_implementations)]

mod archive;
mod mounted;
mod rank;
mod reader;

pub use archive::{archives, Archive};
#[doc(hidden)]
pub use archive::read_once;
pub use mounted::Mounted;
pub use reader::{Member, Reader};
pub use urtext_cursor::{Ranges, Refused};
pub use urtext_fields::Guid;
pub use urtext_iostore::{ChunkId, ChunkKind, PackageId};
pub use urtext_pak::{All, Keep, KeptNames, Key, Keys, NotAKey, PakDepartures};

#[cfg(test)]
mod tests;
