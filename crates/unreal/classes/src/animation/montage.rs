// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use urtext_cursor::Refused;
use urtext_packages::{Body, Object, Reference, Value};

use super::event::begins;
use super::timed::{structs, Timed};
use super::{Event, PART};
use crate::stated::Stated;

/// A cooked `UAnimMontage` or `UAnimComposite`: an animation put together from sequences.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct AnimMontage {
    /// The skeleton that it moves, an object of another package.
    pub skeleton: Option<Reference<'static>>,
    /// How long it plays, in seconds.
    pub length: f32,
    /// How many times as fast as its length says the engine plays it.
    pub rate: f32,
    /// What plays, one track for each part of the body. A composite has one.
    pub tracks: Vec<MontageTrack>,
    /// The parts that a game can jump between, in the order the montage lists them. A composite has none.
    pub sections: Vec<MontageSection>,
    /// The events of the montage itself. Those of its sequences are set off too.
    pub events: Vec<Event>,
}

/// One track of a montage: the sequences that play one after another.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct MontageTrack {
    /// The slot it plays in, by which the game's animation graph finds it. `None` for a composite's track.
    pub slot: Option<String>,
    /// What plays, in order.
    pub segments: Vec<Segment>,
}

/// A piece of a sequence that a montage plays.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Segment {
    /// The sequence, or another composite.
    pub animation: Option<Reference<'static>>,
    /// When it begins, in seconds from the montage's start.
    pub at: f32,
    /// The time in the sequence that it begins with.
    pub from: f32,
    /// The time in the sequence that it ends with.
    pub to: f32,
    /// How many times as fast as the sequence it plays. It plays backwards if this is negative. The sequence's own
    /// [rate](crate::AnimSequence::rate) comes on top.
    pub rate: f32,
    /// How many times it plays.
    pub times: u32,
}

/// A part of a montage that a game can jump to by name.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct MontageSection {
    /// The section's name.
    pub name: String,
    /// When it begins, in seconds from the montage's start. It lasts until the next one begins.
    pub at: f32,
    /// The section that plays after it, itself if it repeats, or `None` if the montage ends.
    pub next: Option<String>,
}

impl AnimMontage {
    /// The classes that [`AnimMontage::read`] reads.
    pub const CLASSES: &[&str] = &["AnimMontage", "AnimComposite"];

    /// Reads `object` as a montage. Returns `None` if its class is not one of [`AnimMontage::CLASSES`]. Fails with
    /// [`Refused::Version`] for any engine but Unreal 4.26 and 4.27.
    pub fn read(object: Object) -> Result<Option<AnimMontage>, Refused> {
        if !object.is_a(AnimMontage::CLASSES) {
            return Ok(None);
        }
        let mut c = Body::of(object)?;
        c.versions().need_last_four()?;
        let (mut timed, mut tracks, mut sections) = (Timed::UNSTATED, Vec::new(), Vec::new());
        c.properties(|tag| {
            if timed.takes(&tag)? {
                return Ok(());
            }
            if tag.is("SlotAnimTracks") {
                tracks = structs(&tag, |held| Ok(MontageTrack { slot: Some(held.name("SlotName")?.to_string()), segments: held.value("AnimTrack", 0).map_or(Ok(Vec::new()), segments)? }))?;
            } else if tag.is("AnimationTrack") {
                tracks = vec![MontageTrack { slot: None, segments: tag.value()?.as_ref().map_or(Ok(Vec::new()), segments)? }];
            } else if tag.is("CompositeSections") {
                sections = structs(&tag, section)?;
            }
            Ok(())
        })?;
        let Timed { skeleton, length, rate, events } = timed;
        Ok(Some(AnimMontage { skeleton, length, rate, tracks, sections, events }))
    }
}

// Those of an `FAnimTrack`.
fn segments(track: &Value) -> Result<Vec<Segment>, Refused> {
    Stated::of(track, PART)?.list("AnimSegments")?.iter().map(|held| segment(Stated::of(held, PART)?)).collect()
}

fn segment(held: Stated) -> Result<Segment, Refused> {
    Ok(Segment {
        animation: held.object("AnimReference")?,
        at: held.number("StartPos", 0.0)?,
        from: held.number("AnimStartTime", 0.0)?,
        to: held.number("AnimEndTime", 0.0)?,
        rate: held.number("AnimPlayRate", 1.0)?,
        times: held.read("LoopingCount", 1, |value| if let Value::Int(times) = value { u32::try_from(*times).ok() } else { None })?,
    })
}

fn section(held: Stated) -> Result<MontageSection, Refused> {
    let next = held.name("NextSectionName")?;
    Ok(MontageSection { name: held.name("SectionName")?.to_string(), at: begins(held)?, next: (next != "None").then(|| next.to_string()) })
}
