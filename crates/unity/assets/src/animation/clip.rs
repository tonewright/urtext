// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use urtext_cursor::Refused;
use urtext_motion::{At, Packed};

use super::built::{Dense, TRANSFORM};
use super::keyed::Keyed;
use super::streamed::{Cursor, Streamed};
use super::{AnimationClip, Movement, Moves, Track};
use crate::Pose;

/// The movement of an [`AnimationClip`], checked and still packed. Any number of threads can play it, each with its own
/// [`Player`].
#[derive(Clone, Debug)]
pub struct Clip<'a> {
    of: &'a AnimationClip<'a>,
    parts: Parts<'a>,
    // The number of tracks whose numbers are in ACL's transforms, three for each.
    transformed: usize,
    // Whether another track moves a joint.
    posed: bool,
}

#[derive(Clone, Debug)]
enum Parts<'a> {
    Built(Box<Opened<'a>>),
    Keyed(&'a [Keyed<'a>]),
}

#[derive(Clone, Debug)]
struct Opened<'a> {
    packed: Packed<'a>,
    streamed: Streamed<'a>,
    dense: Dense<'a>,
    constant: &'a [[u8; 4]],
}

/// Plays clips. It keeps what it unpacked around the last moment, so that the next one costs less, and its memory from one
/// clip to the next. To go back in a clip can cost as much as to play it from its start.
#[derive(Clone, Debug, Default)]
pub struct Player {
    motion: urtext_motion::Player,
    cursor: Cursor,
    values: Vec<f32>,
}

impl<'a> Clip<'a> {
    pub(super) fn open(of: &'a AnimationClip<'a>, samples: &'a [u8]) -> Result<Clip<'a>, Refused> {
        // A caller may have changed the tracks, which say how the numbers are cut up.
        let width = match &of.movement {
            Movement::Keyed(curves) => curves.iter().map(Keyed::width).sum(),
            Movement::Built(built) => built.width(),
        };
        if width != of.tracks.iter().map(Track::width).sum() {
            return Err(Refused::Malformed("an animation's tracks"));
        }
        let (parts, transformed) = match &of.movement {
            Movement::Keyed(curves) => (Parts::Keyed(curves), 0),
            Movement::Built(built) => {
                let packed = built.packed(&of.tracks, samples)?;
                let transformed = packed.transforms() * 3;
                let streamed = Streamed::read(built.streamed, built.streamed_width)?;
                (Parts::Built(Box::new(Opened { packed, streamed, dense: built.dense, constant: built.constant })), transformed)
            }
        };
        Ok(Clip { of, parts, transformed, posed: of.tracks[transformed..].iter().any(Track::is_posed) })
    }

    // The moment in ACL's part, which can go on past the clip's end, and could have samples at other times.
    fn at(&self, packed: &Packed, at: At) -> At {
        let (time, rate) = (self.time(at), self.of.sample_rate);
        match at {
            At::Sample(sample) if packed.is_sampled_at(rate) && time == sample as f32 / rate => at,
            _ => At::Seconds(time),
        }
    }

    // The second of a moment that the clip has.
    fn time(&self, at: At) -> f32 {
        let time = match at {
            At::Seconds(time) => time,
            At::Sample(sample) if self.of.sample_rate > 0.0 => sample as f32 / self.of.sample_rate,
            At::Sample(_) => 0.0,
        };
        // Not `clamp`, which gives no number for none.
        time.max(self.of.start).min(self.of.stop)
    }
}

impl Player {
    /// Writes to `pose`, which has one for each joint of a skeleton, what `clip` moves of each. `joints` has the joint of each
    /// [track](AnimationClip::tracks), as [`Skeleton::joints_of`](crate::Skeleton::joints_of) finds them by their paths. What
    /// the clip does not move stays as it is, so a caller begins with the skeleton's own pose.
    pub fn pose(&mut self, clip: &Clip, at: At, joints: &[Option<u32>], pose: &mut [Pose]) {
        if let Parts::Built(opened) = &clip.parts {
            let whole = joints[..clip.transformed.min(joints.len())].chunks(3);
            for (joints, moved) in whole.zip(self.motion.transforms(&opened.packed, clip.at(&opened.packed, at))) {
                if let Some(pose) = joints[0].and_then(|joint| pose.get_mut(joint as usize)) {
                    pose.rotation = moved.rotation;
                    pose.translation = moved.translation;
                    pose.scale = moved.scale;
                }
            }
        }
        if !clip.posed {
            return;
        }
        self.values.clear();
        self.others(clip, at);
        let mut values = &self.values[..];
        for (n, track) in clip.of.tracks.iter().enumerate().skip(clip.transformed) {
            let (held, rest) = values.split_at(track.width());
            values = rest;
            let Some(pose) = joints.get(n).copied().flatten().and_then(|joint| pose.get_mut(joint as usize)) else { continue };
            match (track.moves, held) {
                (Moves::Rotation, &[x, y, z, w]) => pose.rotation = normalized([x, y, z, w]),
                (Moves::Translation, &[x, y, z]) => pose.translation = [x, y, z],
                (Moves::Scale, &[x, y, z]) => pose.scale = [x, y, z],
                (Moves::Euler(order), &[x, y, z]) => pose.rotation = order.quaternion([x, y, z]),
                _ => {}
            }
        }
    }

    /// Returns all numbers of `clip`: those of each [track](AnimationClip::tracks) after those of the one before, as many as its
    /// [width](Track::width).
    pub fn values(&mut self, clip: &Clip, at: At) -> &[f32] {
        self.values.clear();
        if let Parts::Built(opened) = &clip.parts {
            self.values.resize(opened.packed.transforms() * TRANSFORM, 0.0);
            let numbers = self.values.as_chunks_mut::<TRANSFORM>().0;
            for (out, moved) in numbers.iter_mut().zip(self.motion.transforms(&opened.packed, clip.at(&opened.packed, at))) {
                out[..4].copy_from_slice(&moved.rotation);
                out[4..7].copy_from_slice(&moved.translation);
                out[7..].copy_from_slice(&moved.scale);
            }
        }
        self.others(clip, at);
        &self.values
    }

    // Appends the numbers that are not in ACL's transforms.
    fn others(&mut self, clip: &Clip, at: At) {
        let time = clip.time(at);
        match &clip.parts {
            Parts::Built(opened) => {
                let Opened { packed, streamed, dense, constant } = &**opened;
                self.values.extend(self.motion.values(packed, clip.at(packed, at)));
                self.cursor.values(streamed, time, &mut self.values);
                dense.values(time, &mut self.values);
                self.values.extend(constant.iter().map(|&number| f32::from_le_bytes(number)));
            }
            Parts::Keyed(curves) => curves.iter().for_each(|curve| curve.values(time, &mut self.values)),
        }
    }
}

fn normalized(rotation: [f32; 4]) -> [f32; 4] {
    let length = rotation.iter().map(|number| number * number).sum::<f32>().sqrt();
    if length > 0.0 { rotation.map(|number| number / length) } else { rotation }
}
