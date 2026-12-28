// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::{event, named, number, object, stated, structures, Event, Timed, REFUSED};
use crate::{find_value, property, Object, Property, Reference, Value};
use std::borrow::Cow;
use urtext_cursor::{Cursor, Refused};

/// A cooked `UAnimMontage` or `UAnimComposite`: an animation put together from sequences.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct AnimMontage<'p> {
    /// The skeleton that it moves, an object of another package.
    pub skeleton: Option<Reference<'p>>,
    /// How long it plays, in seconds.
    pub length: f32,
    /// How many times as fast as its length says the engine plays it.
    pub rate: f32,
    /// What plays, one track for each part of the body. A composite has one.
    pub tracks: Vec<MontageTrack<'p>>,
    /// The parts that a game can jump between, in the order the montage lists them. A composite has none.
    pub sections: Vec<MontageSection<'p>>,
    /// The events of the montage itself. Those of its sequences are set off too.
    pub events: Vec<Event<'p>>,
}

/// One track of a montage: the sequences that play one after another.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct MontageTrack<'p> {
    /// The slot it plays in, by which the game's animation graph finds it. `None` for a composite's track.
    pub slot: Option<Cow<'p, str>>,
    /// What plays, in order.
    pub segments: Vec<Segment<'p>>,
}

/// A piece of a sequence that a montage plays.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Segment<'p> {
    /// The sequence, or another composite.
    pub animation: Option<Reference<'p>>,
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
pub struct MontageSection<'p> {
    /// The section's name.
    pub name: Cow<'p, str>,
    /// When it begins, in seconds from the montage's start. It lasts until the next one begins.
    pub at: f32,
    /// The section that plays after it, itself if it repeats, or `None` if the montage ends.
    pub next: Option<Cow<'p, str>>,
}

impl<'p> AnimMontage<'p> {
    /// The classes that [`AnimMontage::read`] reads.
    pub const CLASSES: &'static [&'static str] = &["AnimMontage", "AnimComposite"];

    /// Reads `object` as a montage. Returns `None` if its class is not one of [`AnimMontage::CLASSES`]. Fails with
    /// [`Refused::Version`] for any engine but Unreal 4.26 and 4.27.
    pub fn read(object: Object<'p>) -> Result<Option<AnimMontage<'p>>, Refused> {
        if !object.is_a(AnimMontage::CLASSES) {
            return Ok(None);
        }
        let package = object.header();
        package.last_four()?;
        let (mut timed, mut tracks, mut sections) = (Timed::UNSTATED, Vec::new(), Vec::new());
        property::tagged(&mut Cursor::new(object.data()?), package, object.export(), |tag| {
            if timed.takes(&tag, package)? {
                return Ok(());
            }
            if tag.is(package, "SlotAnimTracks") {
                let track = |held: &Vec<Property<'p>>| Ok(MontageTrack { slot: Some(named(held, "SlotName")?), segments: segments(held, &["AnimTrack", "AnimSegments"])? });
                tracks = structures(&tag, package)?.iter().map(track).collect::<Result<_, Refused>>()?;
            } else if tag.is(package, "AnimationTrack") {
                let held = if let Some(Value::Struct(held)) = tag.value(package)? { held } else { Vec::new() };
                tracks = vec![MontageTrack { slot: None, segments: segments(&held, &["AnimSegments"])? }];
            } else if tag.is(package, "CompositeSections") {
                sections = structures(&tag, package)?.iter().map(|held| section(held)).collect::<Result<_, Refused>>()?;
            }
            Ok(())
        })?;
        let Timed { skeleton, length, rate, events } = timed;
        Ok(Some(AnimMontage { skeleton, length, rate, tracks, sections, events }))
    }
}

fn segments<'p>(track: &[Property<'p>], path: &[&str]) -> Result<Vec<Segment<'p>>, Refused> {
    match find_value(track, path) {
        Some(Value::Array(elements)) => elements.iter().map(|element| if let Value::Struct(held) = element { segment(held) } else { Err(REFUSED) }).collect(),
        None => Ok(Vec::new()),
        Some(_) => Err(REFUSED),
    }
}

fn segment<'p>(held: &[Property<'p>]) -> Result<Segment<'p>, Refused> {
    let times = stated(held, &["LoopingCount"], 1, |value| if let Value::Int(times) = value { u32::try_from(*times).ok() } else { None })?;
    Ok(Segment {
        animation: object(held, "AnimReference")?,
        at: number(held, "StartPos", 0.0)?,
        from: number(held, "AnimStartTime", 0.0)?,
        to: number(held, "AnimEndTime", 0.0)?,
        rate: number(held, "AnimPlayRate", 1.0)?,
        times,
    })
}

fn section<'p>(held: &[Property<'p>]) -> Result<MontageSection<'p>, Refused> {
    let next = named(held, "NextSectionName")?;
    Ok(MontageSection { name: named(held, "SectionName")?, at: event::begins(held)?, next: (next != "None").then_some(next) })
}
