// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use urtext_cursor::Refused;
use urtext_motion::{Packed, Split, MOST_SAMPLES};

use super::{Moves, Track};
use crate::fields::{Found, Needs};

pub(super) const WHOLE_NUMBERS: Refused = Refused::unsupported("an animation curve of whole numbers");

// The numbers of a sample in ACL's transform: a rotation, a translation and a scale.
pub(super) const TRANSFORM: usize = 10;

// A clip as the engine builds it for its animator. Each part has some of the numbers of a sample, in this order: those that
// ACL packed, which only some games have, those that are streamed, dense and constant.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Built<'v> {
    acl: Acl<'v>,
    pub(super) streamed: (&'v [[u8; 4]], usize),
    pub(super) dense: Dense<'v>,
    pub(super) constant: &'v [[u8; 4]],
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Acl<'v> {
    clips: &'v [u8],
    database: &'v [u8],
    width: usize,
}

// Every curve at every sample.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Dense<'v> {
    samples: &'v [[u8; 4]],
    width: usize,
    rate: f32,
    begin: f32,
}

impl<'v> Built<'v> {
    // `muscle` is a `ClipMuscleConstant`.
    pub(super) fn read(muscle: &Found<'v>, tracks: &[Track]) -> Result<Built<'v>, Refused> {
        let clip = Found::of(&muscle.part("m_Clip")?.part("data")?);
        let (streamed, dense, constant) = (Found::of(&clip.part("m_StreamedClip")?), clip.part("m_DenseClip")?, clip.part("m_ConstantClip")?);
        // Unity 6 counts these apart, and how it stores them is not known.
        if streamed.has("discreteCurveCount") && streamed.number("discreteCurveCount")? != 0 {
            return Err(WHOLE_NUMBERS);
        }
        let built = Built {
            acl: if clip.has("m_aclClip") { Acl::read(&Found::of(&clip.part("m_aclClip")?))? } else { Acl::default() },
            streamed: (streamed.packed("data")?, streamed.number("curveCount")? as usize),
            dense: Dense { samples: dense.packed("m_SampleArray")?, width: dense.number("m_CurveCount")? as usize, rate: dense.float("m_SampleRate")?, begin: dense.float("m_BeginTime")? },
            constant: constant.packed("data")?,
        };
        let dense = built.dense;
        if dense.width > 0 && (dense.samples.is_empty() || !dense.samples.len().is_multiple_of(dense.width) || dense.samples.len() / dense.width > MOST_SAMPLES || !dense.rate.is_finite() || !dense.begin.is_finite()) {
            return Err(Refused::Malformed("m_DenseClip"));
        }
        if built.width() != tracks.iter().map(Track::width).sum() {
            return Err(Refused::Malformed("m_ClipBindingConstant"));
        }
        Ok(built)
    }

    // The numbers of a sample.
    pub(super) fn width(&self) -> usize {
        [self.streamed.1, self.dense.width, self.constant.len()].into_iter().fold(self.acl.width, usize::saturating_add)
    }

    pub(super) fn packed<'a>(&'a self, tracks: &[Track], samples: &'a [u8]) -> Result<Packed<'a>, Refused> {
        let Acl { clips, database, width } = self.acl;
        let [transforms, values] = Packed::apart(clips)?;
        let packed = Packed::read(transforms, values, (!database.is_empty()).then_some(Split { database, samples }))?;
        let whole = tracks.chunks(3).take(packed.transforms()).filter(|of| {
            matches!(of, [Track { moves: Moves::Rotation, path, .. }, Track { moves: Moves::Translation, path: second, .. }, Track { moves: Moves::Scale, path: third, .. }] if path == second && path == third)
        });
        if packed.transforms() * TRANSFORM + packed.values() != width || whole.count() != packed.transforms() {
            return Err(Refused::Malformed("m_aclClip"));
        }
        if !packed.is_plain() {
            return Err(Refused::unsupported("an animation that leaves out what is as in its skeleton"));
        }
        Ok(packed)
    }
}

impl<'v> Acl<'v> {
    fn read(of: &Found<'v>) -> Result<Acl<'v>, Refused> {
        let database = if of.has("m_databaseData") { of.bytes("m_databaseData")? } else { &[] };
        Ok(Acl { clips: of.bytes("m_clipData")?, database, width: of.number("m_CurveCount")? as usize })
    }
}

impl Dense<'_> {
    // Appends the value of each curve.
    pub(super) fn values(&self, time: f32, out: &mut Vec<f32>) {
        if self.width == 0 {
            return;
        }
        let last = self.samples.len() / self.width - 1;
        let at = ((time - self.begin) * self.rate).clamp(0.0, last as f32);
        let (first, part) = (at as usize, at.fract());
        let sample = |n: usize| self.samples[n * self.width..][..self.width].iter().map(|&number| f32::from_le_bytes(number));
        out.extend(sample(first).zip(sample((first + 1).min(last))).map(|(a, b)| a + (b - a) * part));
    }
}
