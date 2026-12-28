// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::Pose;
use urtext_cursor::Refused;
use urtext_motion::{At, Packed};

/// The movement of an [`AnimSequence`](crate::AnimSequence), checked and still packed. Any number of threads can play it,
/// each with its own [`Player`].
#[derive(Clone, Debug)]
pub struct Clip<'a> {
    bones: &'a [u16],
    packed: Packed<'a>,
}

/// Plays clips. It keeps the samples around the last pose, so that the next pose costs less, and its memory from one clip
/// to the next.
#[derive(Clone, Debug, Default)]
pub struct Player(urtext_motion::Player);

impl<'a> Clip<'a> {
    pub(super) fn open([bones, curves]: [&'a [u8]; 2], codecs: [&str; 2], moved: &'a [u16], named: usize, additive: bool) -> Result<Clip<'a>, Refused> {
        // Another codec's bytes can fail in any way, as they do not say that they are not a clip of ACL.
        let packed = Packed::read(bones, curves, None).map_err(|why| {
            let other = [bones, curves].into_iter().zip(codecs).find(|(bytes, codec)| !bytes.is_empty() && !codec.contains("ACL"));
            other.map_or(why, |(_, codec)| Refused::Unsupported(format!("an animation packed by {codec}").into()))
        })?;
        if packed.transforms() != moved.len() {
            return Err(Refused::Malformed("an animation's bones"));
        }
        if packed.values() != named {
            return Err(Refused::Malformed("an animation's curves"));
        }
        // The rest of an additive animation is to add nothing, which is in the header. It counts as not plain, as its
        // scale is zero and not one.
        if !additive && !packed.is_plain() {
            return Err(Refused::unsupported("an animation that leaves out what is as in its skeleton"));
        }
        Ok(Clip { bones: moved, packed })
    }

    /// Returns the number of samples from its start to its end. Those of a loop end with the first again.
    pub fn samples(&self) -> usize {
        self.packed.samples()
    }

    /// Returns the number of samples in a second.
    pub fn sample_rate(&self) -> f32 {
        self.packed.sample_rate()
    }

    /// Returns the seconds from its start to its end.
    pub fn duration(&self) -> f32 {
        self.packed.duration()
    }
}

impl Player {
    /// Writes the pose of each bone that `clip` moves to `pose`, which has one for each bone of the skeleton. The others
    /// stay as they are, so a caller begins with the skeleton's own pose. For an [additive](crate::Additive) clip it begins
    /// with what adds nothing: no rotation, and a translation and scale of zero. A bone that `pose` has no place for is
    /// left out.
    pub fn pose(&mut self, clip: &Clip, at: At, pose: &mut [Pose]) {
        for (&bone, track) in clip.bones.iter().zip(self.0.transforms(&clip.packed, at)) {
            if let Some(pose) = pose.get_mut(usize::from(bone)) {
                // Field by field, as making a whole `Pose` compiles to seven times the work.
                pose.rotation = track.rotation;
                pose.translation = track.translation;
                pose.scale = track.scale;
            }
        }
    }

    /// Returns the value of each curve of `clip`, in the order of [`AnimSequence::curves`](crate::AnimSequence::curves).
    pub fn curves(&mut self, clip: &Clip, at: At) -> &[f32] {
        self.0.values(&clip.packed, at)
    }
}
