// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The game a command line gives Urtext's tools: its folders, its keys, its mappings and how its engine departs, opened
//! from the disk on as many threads as asked for.

mod each;
mod given;

pub use each::{each, in_turn};
pub use given::{number, Given, Told, OPTIONS};
