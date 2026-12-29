// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reads Unity's archives, which games ship as asset bundles and players: files packed one after another, then cut into
//! compressed blocks. [`Archive::read`] opens the engine's own form, `UnityFS`. The reader of another form fills in a
//! [`Listing`].

#![warn(missing_debug_implementations)]

mod archive;
mod head;
mod kept;
mod listing;
mod member;
mod unityfs;

pub use archive::{Archive, Entry, Unscramble};
pub use listing::Listing;
pub use member::{Member, Unpacker};

#[cfg(test)]
mod tests;
