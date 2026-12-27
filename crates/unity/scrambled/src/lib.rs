// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reads Unity archives in a form that starts with `mhy1`. A game's files are cut into blocks and packed as in Unity's own
//! archives, but the list is laid out in another way, and the start of the list and of each block is scrambled by tables
//! that the game holds. The caller supplies them as [`ScrambleTables`]. None are shipped.

#![warn(missing_debug_implementations)]

mod list;
mod tables;

pub use list::{archive, archives};
pub use tables::{NotTables, ScrambleTables};

#[cfg(test)]
mod tests;
