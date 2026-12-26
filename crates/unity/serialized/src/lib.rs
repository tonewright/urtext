// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Unity's serialized files, such as `resources.assets`, `level0` and the files in an asset bundle. Each holds objects
//! by number, and names the files that its objects refer to.

#![warn(missing_debug_implementations)]

mod file;
mod head;

pub use file::{Object, SerializedFile};

#[cfg(test)]
mod tests;
