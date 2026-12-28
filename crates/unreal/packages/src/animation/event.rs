// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::{named, number, object, REFUSED};
use crate::{Property, Reference};
use std::borrow::Cow;
use urtext_cursor::Refused;
use urtext_names::enumerated;

/// Something that an animation sets off as it plays, such as a sound or an effect: the engine's animation notify.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Event<'p> {
    /// The event's name.
    pub name: Cow<'p, str>,
    /// When it begins, in seconds from the animation's start.
    pub at: f32,
    /// How long it lasts, in seconds, or `None` if it is over at once.
    pub lasting: Option<f32>,
    /// The object that says what happens, usually one of the package's own. `None` if the event is only a name.
    pub object: Option<Reference<'p>>,
}

pub(super) fn of<'p>(held: &[Property<'p>]) -> Result<Event<'p>, Refused> {
    let (once, state) = (object(held, "Notify")?, object(held, "NotifyStateClass")?);
    let lasting = if state.is_some() { Some(number(held, "Duration", 0.0)?) } else { None };
    Ok(Event { name: named(held, "NotifyName")?, at: begins(held)?, lasting, object: state.or(once) })
}

// When a thing that is linked to a part of a montage begins (`FAnimLinkableElement::GetTime`).
pub(super) fn begins(held: &[Property]) -> Result<f32, Refused> {
    let (value, begin) = (number(held, "LinkValue", 0.0)?, number(held, "SegmentBeginTime", 0.0)?);
    let length = number(held, "SegmentLength", 0.0)?;
    match enumerated(&named(held, "LinkMethod")?) {
        // The engine's own choice, which it leaves out.
        "None" | "Absolute" => Ok(value),
        "Relative" => Ok(begin + value),
        "Proportional" => Ok(begin + value * length),
        _ => Err(REFUSED),
    }
}
