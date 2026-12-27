// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

// The index of a game: a page for each of its files, and the lookup over them all.

mod catalogue;
mod draft;
mod named;
mod page;
mod wanted;

pub(crate) use catalogue::Place;
pub use catalogue::{Asset, Catalogue, FileId};
pub(crate) use named::same_file;
pub use page::Page;
#[cfg(test)]
pub(crate) use page::{FORM, MARK};
pub use wanted::Wanted;
