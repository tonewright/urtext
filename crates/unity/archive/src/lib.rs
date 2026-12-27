// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reads Unity's archives, which games ship as asset bundles and players: files packed one after another, then cut into
//! compressed blocks. [`Archive::read`] opens the engine's own form, `UnityFS`. The reader of another form fills in a
//! [`Listing`].

#![warn(missing_debug_implementations)]

mod archive;
mod contents;
mod head;
mod listing;
mod unityfs;

pub use archive::{Archive, Entry};
pub use contents::{Contents, Member};
pub use listing::{Listing, Unscramble};

#[cfg(test)]
mod tests;
