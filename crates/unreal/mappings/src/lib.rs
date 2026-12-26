// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! A game's mappings, read from a `.usmap` file: the names and types of the properties of every class and struct, which a
//! game that ships its packages without property names keeps in its program alone.

#![warn(missing_debug_implementations)]

mod mappings;
mod read;

pub use mappings::{Field, Kind, Mappings, Schema, Shape};
pub use urtext_cursor::Refused;

#[cfg(test)]
mod tests;
