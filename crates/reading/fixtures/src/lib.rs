// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the tests of every engine's readers share: blocks packed in memory in each codec that `urtext-blocks` reads, clips
//! that ACL packed, and a source that records what is read of it.

#![warn(missing_debug_implementations)]

mod clip;
mod packing;
mod recorded;

pub use clip::{clip, clip_apart, Decoded};
pub use packing::{patterned, Packing};
pub use recorded::Recorded;
