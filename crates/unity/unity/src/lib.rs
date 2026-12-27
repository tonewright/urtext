// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reads the files of games made with Unity, without the engine. This is the crate a tool depends on; the other
//! `urtext-*` crates are its parts.
//!
//! To find and read the objects of a whole game:
//!
//! 1. [`Indexer::page`] reads a [`Page`] from each file of the game: which archives and files it holds, and the assets in
//!    them that are [`Wanted`]. Share the indexer between as many threads as you like. If the game scrambled its archives,
//!    you supply its [`ScrambleTables`].
//! 2. [`Indexer::game`] makes a [`Game`] of the pages. Its [`Catalogue`] lists the assets.
//! 3. [`Game::open`] opens the file that holds an asset, and [`Game::load`] reads the asset. [`Game::follow`] finds the object
//!    that a [`Reference`] refers to, and [`Game::stream`] reads the large data that an object keeps in a file of its own.
//! 4. Save [`Page::bytes`] of each file and [`Trees::bytes`]. The next time, only files that changed are read again.
//!
//! To read one file alone:
//!
//! 1. [`archives`](files::archives) opens the archives in it, and lists what each holds. [`Contents`](files::Contents) reads the files in one.
//! 2. [`SerializedFile::read`](files::SerializedFile::read) reads what a file holds: its [objects](files::Object), by number.
//! 3. [`SerializedFile::tree`](files::SerializedFile::tree) returns the [`Tree`] that says how objects of one [`Kind`] are stored. Many files lack
//!    their trees, and [`Trees`] keeps those of the others.
//! 4. [`Ranges::range`](files::Ranges::range) reads an object's bytes from the file, at [`Object::at`](files::Object::at). [`Tree::object`] checks them, and each
//!    [`Value`] in it is read when it is asked for.
//!
//! Whatever cannot be read fails with [`Refused`], which says why. Nothing is guessed.

#![warn(missing_debug_implementations)]

mod game;
mod indexer;

pub use game::{Game, Loaded, Opened, Target};
pub use indexer::Indexer;
pub use read_at::{OnDisk, ReadAt};
pub use urtext_archive::Unpacker;
pub use urtext_catalogue::{Asset, Catalogue, FileId, Page, Wanted};
pub use urtext_cursor::Refused;
pub use urtext_scrambled::{NotTables, ScrambleTables};
pub use urtext_trees::{Array, Fields, Hash128, Items, Kind, Reference, Struct, Tree, Trees, Value};

/// Reads single files: the archives in one, and what a serialized file holds.
pub mod files {
    pub use urtext_archive::{Archive, Contents, Entry, Member};
    pub use urtext_catalogue::archives;
    pub use urtext_cursor::{safe_path, Ranges};
    pub use urtext_serialized::{Object, SerializedFile};
}

#[cfg(test)]
mod tests;
