// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Unity's type trees and the objects stored by them.
//!
//! Unity writes an object as its fields one after another, with no names, types or lengths. A [`Tree`] says what they
//! are. A file holds the trees of its own objects, unless they were stripped; [`Trees`] keeps those of a whole game, so
//! that one file's trees read another's objects. A tree that no file holds can be [supplied](Trees::supply) as text.

#![warn(missing_debug_implementations)]

mod hash;
mod kept;
mod layouts;
mod names;
mod saved;
mod tree;
mod value;
mod walk;

pub use hash::Hash128;
#[doc(hidden)]
pub use kept::Missed;
pub use kept::{Kind, Trees};
pub use layouts::{NotLayouts, Supplied};
pub use tree::Tree;
pub use value::{Array, Fields, Items, Reference, Struct, Value};

#[cfg(test)]
mod tests;
