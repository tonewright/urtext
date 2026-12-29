// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

mod clip;
mod event;
mod montage;
mod sequence;
mod timed;

pub use clip::{Clip, Player};
pub use event::Event;
pub use montage::{AnimMontage, MontageSection, MontageTrack, Segment};
pub use sequence::{Additive, AnimSequence};
pub use urtext_motion::At;

use urtext_cursor::Refused;

const PART: &str = "an animation's properties";
const REFUSED: Refused = Refused::Malformed(PART);
