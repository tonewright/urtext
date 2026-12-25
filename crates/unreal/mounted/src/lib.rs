// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Unreal Engine's paks and IoStore containers mounted over each other as the engine mounts them, a file of any of them
//! read by its path.

mod mounted;
mod rank;
mod reader;

pub use mounted::Mounted;
pub use rank::{rank, Rank};
pub use reader::{Member, Reader};
pub use urtext_cursor::Refused;
pub use urtext_iostore::{ChunkId, Kind, PackageId};

#[cfg(test)]
mod tests;
