// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reads Unity's archives (`UnityFS`), which games ship as asset bundles and players: files packed one after another, then
//! cut into compressed blocks.

#![warn(missing_debug_implementations)]

mod archive;
mod contents;
mod head;

pub use archive::{Archive, Entry};
pub use contents::{Contents, Member};

#[cfg(test)]
mod tests;
