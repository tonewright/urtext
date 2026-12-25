// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Unreal Engine's IoStore containers read without the engine: a `.utoc`, the table of contents, opened with keys the
//! caller brings, and the chunks its `.ucas` files hold, found by path or by id and read whole or a range of them.

mod container;
mod directory;
mod extract;
mod header;
mod id;
mod member;
mod table;

pub use container::{part_name, Chunk, Container};
pub use extract::Extractor;
pub use header::Header;
pub use id::{ChunkId, ChunkKind};
pub use member::Member;
pub use urtext_cursor::{Guid, Refused};
pub use urtext_index::{Keep, Key, Keys, KeptNames};
pub use urtext_names::PackageId;

#[cfg(test)]
mod tests;
