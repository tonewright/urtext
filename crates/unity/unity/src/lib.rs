// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reads the files of games made with Unity, without the engine. This is the crate a tool depends on; the other
//! `urtext-*` crates are its parts.
//!
//! 1. [`Archive::read`] lists the files in an archive, and [`Contents`] reads them. If the game scrambled its archives,
//!    [`ScrambleTables::archives`] lists them instead, by tables that you supply. A game keeps some files outside
//!    archives, and those are read in the same way.
//! 2. [`SerializedFile::read`] reads what a file holds: its [objects](Object), by number.
//! 3. [`SerializedFile::tree`] returns the [`Tree`] that says how objects of one [`Kind`] are stored. Many files lack
//!    their trees, and [`Trees`] keeps those of the others: open every file of the game first, then read objects.
//! 4. [`Ranges::range`] reads an object's bytes from the file, at [`Object::at`]. [`Tree::object`] checks them, and each
//!    [`Value`] in it is read when it is asked for.
//!
//! Whatever cannot be read fails with [`Refused`], which says why. Nothing is guessed.

#![warn(missing_debug_implementations)]

pub use read_at::{OnDisk, ReadAt};
pub use urtext_archive::{Archive, Contents, Entry, Member};
pub use urtext_cursor::{Ranges, Refused};
pub use urtext_scrambled::{NotTables, ScrambleTables};
pub use urtext_serialized::{Object, SerializedFile};
pub use urtext_trees::{Array, Fields, Hash128, Items, Kind, Reference, Struct, Tree, Trees, Value};
