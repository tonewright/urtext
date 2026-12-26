// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reads a game's mappings from a `.usmap` file: the names and types of the properties of every class and struct. A
//! game that ships its packages without property names keeps these in its executable only.

#![warn(missing_debug_implementations)]

mod mappings;
mod read;

pub use mappings::{Field, Kind, Mappings, Schema, Shape};
pub use urtext_cursor::Refused;

#[cfg(test)]
mod tests;
