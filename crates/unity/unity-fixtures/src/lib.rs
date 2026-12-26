// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Makes Unity's files in memory for tests: type trees, objects stored by them, and serialized files, as the engine
//! writes them.

#![warn(missing_debug_implementations)]

mod object;
mod serialized;
mod tree;

pub use object::{object, OBJECT};
pub use serialized::{Kinds, Serialized};
pub use tree::{tree, Node};
