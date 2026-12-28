// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

mod clip;
mod event;
mod montage;
mod sequence;

pub use clip::{Clip, Player};
pub use event::Event;
pub use montage::{AnimMontage, MontageSection, MontageTrack, Segment};
pub use sequence::{Additive, AnimSequence};
pub use urtext_motion::At;

use crate::property::Tag;
use crate::{find_value, Header, Property, Reference, Value};
use std::borrow::Cow;
use urtext_cursor::Refused;

// What a sequence and a montage both state (`UAnimSequenceBase`).
struct Timed<'p> {
    skeleton: Option<Reference<'p>>,
    length: f32,
    rate: f32,
    events: Vec<Event<'p>>,
}

impl<'p> Timed<'p> {
    const UNSTATED: Timed<'static> = Timed { skeleton: None, length: 0.0, rate: 1.0, events: Vec::new() };

    // Returns whether the property is one of these.
    fn takes(&mut self, tag: &Tag<'_, 'p>, package: &'p Header) -> Result<bool, Refused> {
        if tag.is(package, "Skeleton") {
            self.skeleton = package.reference(tag.object()?);
        } else if tag.is(package, "SequenceLength") {
            self.length = float(tag, package)?;
        } else if tag.is(package, "RateScale") {
            self.rate = float(tag, package)?;
        } else if tag.is(package, "Notifies") {
            self.events = structures(tag, package)?.iter().map(|held| event::of(held)).collect::<Result<_, Refused>>()?;
        } else {
            return Ok(false);
        }
        Ok(true)
    }
}

const REFUSED: Refused = Refused::Malformed("an animation's properties");

fn float<'p>(tag: &Tag<'_, 'p>, package: &'p Header) -> Result<f32, Refused> {
    match tag.value(package)? {
        Some(Value::Float(value)) => Ok(value),
        None => Ok(0.0),
        Some(_) => Err(REFUSED),
    }
}

// The elements of an array of structs, each as the properties it states.
fn structures<'p>(tag: &Tag<'_, 'p>, package: &'p Header) -> Result<Vec<Vec<Property<'p>>>, Refused> {
    match tag.value(package)? {
        Some(Value::Array(elements)) => elements.into_iter().map(|element| if let Value::Struct(held) = element { Ok(held) } else { Err(REFUSED) }).collect(),
        None => Ok(Vec::new()),
        Some(_) => Err(REFUSED),
    }
}

// What a struct states, or `unstated` if it leaves the property out.
fn stated<T>(held: &[Property], path: &[&str], unstated: T, read: impl FnOnce(&Value) -> Option<T>) -> Result<T, Refused> {
    find_value(held, path).map_or(Ok(unstated), |value| read(value).ok_or(REFUSED))
}

fn number(held: &[Property], name: &str, unstated: f32) -> Result<f32, Refused> {
    stated(held, &[name], unstated, |value| if let Value::Float(value) = value { Some(*value) } else { None })
}

fn named<'p>(held: &[Property<'p>], name: &str) -> Result<Cow<'p, str>, Refused> {
    match find_value(held, &[name]) {
        Some(Value::Name(name)) => Ok(name.clone()),
        None => Ok("None".into()),
        Some(_) => Err(REFUSED),
    }
}

fn object<'p>(held: &[Property<'p>], name: &str) -> Result<Option<Reference<'p>>, Refused> {
    match find_value(held, &[name]) {
        Some(Value::Object(object)) => Ok(object.clone()),
        None => Ok(None),
        Some(_) => Err(REFUSED),
    }
}
