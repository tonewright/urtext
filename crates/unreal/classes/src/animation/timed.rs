// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use urtext_cursor::Refused;
use urtext_packages::{Reference, Tag, Value};

use super::{Event, PART, REFUSED};
use crate::stated::Stated;

// What a sequence and a montage both state (`UAnimSequenceBase`).
pub(super) struct Timed {
    pub(super) skeleton: Option<Reference<'static>>,
    pub(super) length: f32,
    pub(super) rate: f32,
    pub(super) events: Vec<Event>,
}

impl Timed {
    pub(super) const UNSTATED: Timed = Timed { skeleton: None, length: 0.0, rate: 1.0, events: Vec::new() };

    // Returns whether the property is one of these.
    pub(super) fn takes(&mut self, tag: &Tag) -> Result<bool, Refused> {
        if tag.is("Skeleton") {
            self.skeleton = tag.object()?.map(Reference::into_owned);
        } else if tag.is("SequenceLength") {
            self.length = tag.float()?;
        } else if tag.is("RateScale") {
            self.rate = tag.float()?;
        } else if tag.is("Notifies") {
            self.events = structs(tag, Event::of)?;
        } else {
            return Ok(false);
        }
        Ok(true)
    }
}

// What `read` makes of each element of an array of structs.
pub(super) fn structs<T>(tag: &Tag, read: impl Fn(Stated) -> Result<T, Refused>) -> Result<Vec<T>, Refused> {
    match tag.value()? {
        Some(Value::Array(elements)) => elements.iter().map(|element| read(Stated::of(element, PART)?)).collect(),
        None => Ok(Vec::new()),
        Some(_) => Err(REFUSED),
    }
}
