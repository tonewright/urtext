// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use urtext_cursor::Refused;
use urtext_names::enumerated;
use urtext_packages::Reference;

use super::REFUSED;
use crate::stated::Stated;

/// Something that an animation sets off as it plays, such as a sound or an effect: the engine's animation notify.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Event {
    /// The event's name.
    pub name: String,
    /// When it begins, in seconds from the animation's start.
    pub at: f32,
    /// How long it lasts, in seconds, or `None` if it is over at once.
    pub lasting: Option<f32>,
    /// The object that says what happens, usually one of the package's own. `None` if the event is only a name.
    pub object: Option<Reference<'static>>,
}

impl Event {
    pub(super) fn of(held: Stated) -> Result<Event, Refused> {
        let (once, state) = (held.object("Notify")?, held.object("NotifyStateClass")?);
        let lasting = if state.is_some() { Some(held.number("Duration", 0.0)?) } else { None };
        Ok(Event { name: held.name("NotifyName")?.to_string(), at: begins(held)?, lasting, object: state.or(once) })
    }
}

// When a thing that is linked to a part of a montage begins (`FAnimLinkableElement::GetTime`).
pub(super) fn begins(held: Stated) -> Result<f32, Refused> {
    let (value, begin, length) = (held.number("LinkValue", 0.0)?, held.number("SegmentBeginTime", 0.0)?, held.number("SegmentLength", 0.0)?);
    match enumerated(held.name("LinkMethod")?) {
        // The engine's own choice, which it leaves out.
        "None" | "Absolute" => Ok(value),
        "Relative" => Ok(begin + value),
        "Proportional" => Ok(begin + value * length),
        _ => Err(REFUSED),
    }
}
