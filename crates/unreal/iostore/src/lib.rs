// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reads Unreal Engine's IoStore containers without the engine. [`Container::open`] reads a `.utoc` file, the table of
//! contents, with the caller's keys. An [`Extractor`] then reads chunks from the `.ucas` files, whole or by range.

#![warn(missing_debug_implementations)]

mod container;
mod directory;
mod extract;
mod header;
mod member;
mod table;

pub use container::{part_name, Chunk, Container};
pub use extract::Extractor;
pub use header::Header;
pub use member::Member;
pub use urtext_cursor::Refused;
pub use urtext_fields::Guid;
pub use urtext_index::{All, Keep, KeptNames, Key, Keys, NotAKey};
pub use urtext_ids::{ChunkId, ChunkKind, PackageId};

#[cfg(test)]
mod tests;
