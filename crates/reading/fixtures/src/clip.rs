// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use clips::{clips, poses, Clip, MADE, MADE_POSES};

/// What ACL decodes of a clip at some moments: for each, its time and then every number of the sample.
pub type Decoded = Vec<Vec<f32>>;

/// Returns the clip named `name` of those that ACL made, and what it decodes from it.
pub fn clip(name: &str) -> (Clip<'static>, Decoded) {
    first(|clip| clip.name == name)
}

/// Returns a clip whose samples ACL put in a database, and what it decodes from it.
pub fn clip_apart() -> (Clip<'static>, Decoded) {
    first(|clip| !clip.database.is_empty() && !clip.bulk.is_empty())
}

fn first(is: impl Fn(&Clip) -> bool) -> (Clip<'static>, Decoded) {
    clips(MADE).into_iter().zip(poses(MADE_POSES)).find(|(clip, _)| is(clip)).expect("ACL made one")
}
