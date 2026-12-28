// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::Pose;
use portamento::{Error, FloatPlayer, Floats, Header, Transform, TransformPlayer, Transforms};
use urtext_cursor::Refused;

// Over nine hours at thirty a second. A clip that stands still takes no more of the file for more samples.
const MOST_SAMPLES: usize = 1 << 20;

/// The movement of an [`AnimSequence`](crate::AnimSequence), checked and still packed. Any number of threads can play it,
/// each with its own [`Player`].
#[derive(Clone, Debug)]
pub struct Clip<'a> {
    bones: &'a [u16],
    // `None` if it moves no bone.
    transforms: Option<Transforms<'a>>,
    // `None` if it has no curve.
    floats: Option<Floats<'a>>,
}

/// Plays clips. It keeps the samples around the last pose, so that the next pose costs less, and its memory from one clip
/// to the next.
#[derive(Clone, Debug, Default)]
pub struct Player {
    transforms: TransformPlayer,
    floats: FloatPlayer,
    tracks: Vec<Transform>,
    values: Vec<f32>,
}

/// A moment of a clip. One outside of it is the nearest one inside.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum At {
    /// This many seconds from the start, between the samples around it.
    Seconds(f32),
    /// A sample, by its number from zero.
    Sample(usize),
}

impl<'a> Clip<'a> {
    pub(crate) fn open(
        [bones, curves]: [&'a [u8]; 2],
        codecs: [&str; 2],
        moved: &'a [u16],
        named: usize,
        additive: bool,
    ) -> Result<Clip<'a>, Refused> {
        let transforms = opened(bones, codecs[0], |bytes| Transforms::read(bytes, None))?;
        let floats = opened(curves, codecs[1], |bytes| Floats::read(bytes, None))?;
        if transforms.as_ref().map_or(0, Transforms::tracks) != moved.len() {
            return Err(Refused::Malformed("an animation's bones"));
        }
        if floats.as_ref().is_some_and(|floats| floats.width() != 1) || floats.as_ref().map_or(0, Floats::tracks) != named {
            return Err(Refused::Malformed("an animation's curves"));
        }
        // The rest of an additive animation is to add nothing, which is in the header. It counts as not plain, as its
        // scale is zero and not one.
        if !additive && transforms.as_ref().is_some_and(|transforms| !transforms.header().has_plain_rest()) {
            return Err(Refused::unsupported("an animation that leaves out what is as in its skeleton"));
        }
        let clip = Clip { bones: moved, transforms, floats };
        if clip.samples() > MOST_SAMPLES {
            return Err(Refused::Malformed("an animation's samples"));
        }
        Ok(clip)
    }

    fn headers(&self) -> impl Iterator<Item = &Header> {
        self.transforms.iter().map(Transforms::header).chain(self.floats.iter().map(Floats::header))
    }

    /// Returns the number of samples from its start to its end. Those of a loop end with the first again.
    pub fn samples(&self) -> usize {
        self.headers().map(|header| header.samples + usize::from(header.wraps())).max().unwrap_or(0)
    }

    /// Returns the number of samples in a second.
    pub fn sample_rate(&self) -> f32 {
        self.headers().next().map_or(0.0, |header| header.rate)
    }

    /// Returns the seconds from its start to its end.
    pub fn duration(&self) -> f32 {
        self.headers().map(Header::duration).fold(0.0, f32::max)
    }
}

impl Player {
    /// Writes the pose of each bone that `clip` moves to `pose`, which has one for each bone of the skeleton. The others
    /// stay as they are, so a caller begins with the skeleton's own pose. For an [additive](crate::Additive) clip it begins
    /// with what adds nothing: no rotation, and a translation and scale of zero. A bone that `pose` has no place for is
    /// left out.
    pub fn pose(&mut self, clip: &Clip, at: At, pose: &mut [Pose]) {
        let Some(transforms) = &clip.transforms else { return };
        self.tracks.resize(transforms.tracks(), Transform::default());
        match at {
            At::Seconds(time) => self.transforms.pose(transforms, time, &mut self.tracks),
            At::Sample(sample) => self.transforms.sample(transforms, stored(transforms.header(), sample), &mut self.tracks),
        }
        for (&bone, track) in clip.bones.iter().zip(&self.tracks) {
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
        self.values.resize(clip.floats.as_ref().map_or(0, Floats::pose_len), 0.0);
        if let Some(floats) = &clip.floats {
            match at {
                At::Seconds(time) => self.floats.pose(floats, time, &mut self.values),
                At::Sample(sample) => self.floats.sample(floats, stored(floats.header(), sample), &mut self.values),
            }
        }
        &self.values
    }
}

// A loop is stored without its last sample, which is the first again.
fn stored(header: &Header, sample: usize) -> usize {
    if header.wraps() && sample >= header.samples { 0 } else { sample }
}

fn opened<'a, T>(bytes: &'a [u8], codec: &str, read: impl FnOnce(&'a [u8]) -> Result<T, Error>) -> Result<Option<T>, Refused> {
    if bytes.is_empty() {
        return Ok(None);
    }
    read(bytes).map(Some).map_err(|why| match why {
        // Another codec's bytes can end before a clip of ACL would state what it is.
        _ if !codec.contains("ACL") => Refused::Unsupported(format!("an animation packed by {codec}").into()),
        Error::Version(_) | Error::NeedsDatabase => Refused::Unsupported(format!("an animation: {why}").into()),
        Error::Truncated => Refused::Short,
        _ => Refused::Malformed("an animation's packed movement"),
    })
}
