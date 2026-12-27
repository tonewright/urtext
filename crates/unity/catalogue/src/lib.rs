// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! An index of the assets in a Unity game's files.
//!
//! Unity names an object by a file and a number, and nothing in a game lists them all. A [`Page`] is what one file of the
//! game holds: any thread can read one, and its bytes can be saved. A [`Catalogue`] puts the pages of a game together.

#![warn(missing_debug_implementations)]

mod catalogue;
mod draft;
mod named;
mod open;
mod page;
mod wanted;

pub use catalogue::{Asset, Catalogue, FileId, Place};
pub use named::same_file;
pub use open::{archive, archives};
pub use page::Page;
pub use wanted::Wanted;

#[cfg(test)]
mod tests;
