// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Opens the game that a command line gives to Urtext's tools, and runs work over its files on several threads.

mod each;
mod given;

pub use each::{each, in_turn};
pub use given::{holds, number, stem, Given, Told, OPTIONS};
