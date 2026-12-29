// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The movement of an animation as the Animation Compression Library (ACL) packs it, for the readers of every engine.
//!
//! An engine's reader says which bone or curve each number moves. This crate alone knows the decoder,
//! [Portamento](https://github.com/tonewright/portamento), so that another one can take its place here.

#![warn(missing_debug_implementations)]

use portamento::{Bulk, Database, Error, FloatPlayer, Floats, Header, Kind, TransformPlayer, Transforms};
use urtext_cursor::Refused;

pub use portamento::Transform;

/// The most samples that an animation may have, which is over nine hours at thirty a second. One that stands still takes no
/// more of a file for more samples.
pub const MOST_SAMPLES: usize = 1 << 20;

/// A moment of an animation. One outside of it is the nearest one inside.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum At {
    /// This many seconds from the start, between the samples around it.
    Seconds(f32),
    /// A sample, by its number from zero, of as many in a second as [`Packed::sample_rate`] says.
    Sample(usize),
}

/// The samples that a game keeps apart from its clips.
#[derive(Clone, Copy, Debug)]
pub struct Split<'a> {
    /// The database that says where they lie.
    pub database: &'a [u8],
    /// The samples.
    pub samples: &'a [u8],
}

/// The movement of an animation, checked and still packed. Any number of threads can play it, each with its own [`Player`].
#[derive(Clone, Debug)]
pub struct Packed<'a> {
    transforms: Option<Transforms<'a>>,
    values: Option<Floats<'a>>,
}

/// Unpacks samples. It keeps those around the last moment, so that the next one costs less, and its memory from one
/// animation to the next.
#[derive(Clone, Debug, Default)]
pub struct Player {
    players: (TransformPlayer, FloatPlayer),
    transforms: Vec<Transform>,
    values: Vec<f32>,
}

impl<'a> Packed<'a> {
    /// Splits bytes that hold a clip of transforms, one of other values, or first the one and then the other, for
    /// [`Packed::read`]. Each begins at a multiple of 16 bytes.
    pub fn apart(bytes: &'a [u8]) -> Result<[&'a [u8]; 2], Refused> {
        const ALIGNED: usize = 16;
        if bytes.is_empty() {
            return Ok([&[]; 2]);
        }
        let header = Header::read(bytes).map_err(refused)?;
        let first = bytes.get(..header.size).ok_or(Refused::Short)?;
        let second = header.size.checked_next_multiple_of(ALIGNED).and_then(|at| bytes.get(at..)).unwrap_or_default();
        match header.kind {
            Kind::Transform => Ok([first, second]),
            _ if second.is_empty() => Ok([&[], first]),
            _ => Err(Refused::Malformed("an animation's packed movement")),
        }
    }

    /// Opens the clip of an animation's transforms and that of its other values. Either can be empty.
    pub fn read(transforms: &'a [u8], values: &'a [u8], split: Option<Split<'a>>) -> Result<Packed<'a>, Refused> {
        let database = split.map(|split| Database::read(split.database, Bulk::Joined(split.samples))).transpose().map_err(refused)?;
        let packed = Packed {
            transforms: held(transforms).map(|bytes| Transforms::read(bytes, database.as_ref())).transpose().map_err(refused)?,
            values: held(values).map(|bytes| Floats::read(bytes, database.as_ref())).transpose().map_err(refused)?,
        };
        if packed.values.as_ref().is_some_and(|values| values.width() != 1) {
            return Err(Refused::Malformed("an animation's curves"));
        }
        if packed.samples() > MOST_SAMPLES {
            return Err(Refused::Malformed("an animation's samples"));
        }
        Ok(packed)
    }

    /// The number of transforms in a sample.
    pub fn transforms(&self) -> usize {
        self.transforms.as_ref().map_or(0, Transforms::tracks)
    }

    /// The number of other values in a sample.
    pub fn values(&self) -> usize {
        self.values.as_ref().map_or(0, Floats::tracks)
    }

    /// Returns it if what the clip leaves out of a transform is no rotation, no translation and a scale of one, and fails with
    /// [`Refused::Unsupported`] if it is as in the skeleton. Do not ask it of an additive animation, which leaves out what adds
    /// nothing.
    pub fn with_plain_rest(self) -> Result<Packed<'a>, Refused> {
        match self.transforms.as_ref().is_none_or(|transforms| transforms.header().has_plain_rest()) {
            true => Ok(self),
            false => Err(Refused::unsupported("an animation that leaves out what is as in its skeleton")),
        }
    }

    /// The number of samples from its start to its end. Those of a loop end with the first again.
    pub fn samples(&self) -> usize {
        self.headers().map(|header| header.samples + usize::from(header.wraps())).max().unwrap_or(0)
    }

    /// The number of samples in a second, or 0 if it is empty.
    pub fn sample_rate(&self) -> f32 {
        self.headers().next().map_or(0.0, |header| header.rate)
    }

    /// Whether all it holds has `rate` samples in a second.
    pub fn is_sampled_at(&self, rate: f32) -> bool {
        self.headers().all(|header| header.rate == rate)
    }

    /// The seconds from its start to its end.
    pub fn duration(&self) -> f32 {
        self.headers().map(Header::duration).fold(0.0, f32::max)
    }

    // A moment of the animation in the one of its clips that has `header`. The two can have samples at other times.
    fn moment(&self, header: &Header, at: At) -> At {
        match at {
            At::Sample(sample) if header.rate != self.sample_rate() => At::Seconds(sample as f32 / self.sample_rate()),
            // A loop is stored without its last sample, which is the first again.
            At::Sample(sample) if header.wraps() && sample >= header.samples => At::Sample(0),
            at => at,
        }
    }

    fn headers(&self) -> impl Iterator<Item = &Header> {
        self.transforms.iter().map(Transforms::header).chain(self.values.iter().map(Floats::header))
    }
}

impl Player {
    /// Unpacks the transforms at a moment, in the order of the clip.
    pub fn transforms(&mut self, packed: &Packed, at: At) -> &[Transform] {
        self.transforms.resize(packed.transforms(), Transform::default());
        if let Some(clip) = &packed.transforms {
            match packed.moment(clip.header(), at) {
                At::Seconds(time) => self.players.0.pose(clip, time, &mut self.transforms),
                At::Sample(sample) => self.players.0.sample(clip, sample, &mut self.transforms),
            }
        }
        &self.transforms
    }

    /// Unpacks the other values at a moment, in the order of the clip.
    pub fn values(&mut self, packed: &Packed, at: At) -> &[f32] {
        self.values.resize(packed.values(), 0.0);
        if let Some(clip) = &packed.values {
            match packed.moment(clip.header(), at) {
                At::Seconds(time) => self.players.1.pose(clip, time, &mut self.values),
                At::Sample(sample) => self.players.1.sample(clip, sample, &mut self.values),
            }
        }
        &self.values
    }
}

fn held(bytes: &[u8]) -> Option<&[u8]> {
    (!bytes.is_empty()).then_some(bytes)
}

fn refused(why: Error) -> Refused {
    match why {
        Error::Version(version) => Refused::Unsupported(format!("an animation of {version}").into()),
        Error::NeedsDatabase => Refused::unsupported("an animation that lacks the database of its samples"),
        Error::Truncated => Refused::Short,
        _ => Refused::Malformed("an animation's packed movement"),
    }
}

#[cfg(test)]
mod tests;
