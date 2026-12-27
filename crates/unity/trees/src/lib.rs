// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Unity's type trees and the objects stored by them.
//!
//! Unity writes an object as its fields one after another, with no names, types or lengths. A [`Tree`] says what they
//! are. A file holds the trees of its own objects, unless they were stripped; [`Trees`] keeps those of a whole game, so
//! that one file's trees read another's objects.

#![warn(missing_debug_implementations)]

mod kept;
mod names;
mod saved;
mod tree;
mod value;
mod walk;

pub use kept::{Hash128, Kind, Trees};
pub use tree::Tree;
pub use value::{Array, Fields, Items, Reference, Struct, Value};

#[cfg(test)]
mod tests;
