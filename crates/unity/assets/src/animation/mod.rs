// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

mod built;
mod clip;
mod keyed;
mod streamed;
mod track;

pub use clip::{Clip, Player};
pub use track::{EulerOrder, Moves, Property, Track};
pub use urtext_motion::At;

use urtext_cursor::Refused;
use urtext_trees::{Reference, Struct};

use crate::fields::{Found, Needs};
use crate::Data;
use built::Built;
use keyed::{Keyed, BACK_AND_FORTH};

/// How objects move, and any other property of them changes (`AnimationClip`).
///
/// It borrows its curves and its names from the object that it is read from. A game can keep part of the movement in another
/// file: fetch its [`data`](AnimationClip::data), and give the bytes to [`AnimationClip::clip`].
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct AnimationClip<'v> {
    /// Its name.
    pub name: &'v str,
    /// The number of samples in a second.
    pub sample_rate: f32,
    /// The second at which it starts, 0 for most.
    pub start: f32,
    /// The second at which it ends. It is the same as the start for a clip of one pose.
    pub stop: f32,
    /// Whether it starts again once it ends.
    pub repeats: bool,
    /// What each run of its numbers moves.
    pub tracks: Vec<Track<'v>>,
    /// The objects that a [`Property`] can refer to while it plays, such as the pictures of a flip book.
    pub objects: Vec<Option<Reference>>,
    /// The numbers that an additive clip was made against, one for each of its own. The engine adds the difference to another
    /// clip. Empty if it is not additive.
    pub additive_base: Vec<f32>,
    /// Its events, in the order it lists them.
    pub events: Vec<Event<'v>>,
    /// The samples that lie apart, held and empty for most clips.
    pub data: Data<'v>,
    movement: Movement<'v>,
}

/// A function that a clip calls in the scripts of the animated object as it plays.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Event<'v> {
    /// When, in seconds.
    pub at: f32,
    /// The function's name. It is given one of the four values below.
    pub function: &'v str,
    /// A text.
    pub text: &'v str,
    /// An object.
    pub object: Option<Reference>,
    /// A number.
    pub float: f32,
    /// A whole number.
    pub integer: i32,
}

// What a clip moves, and when, however it stores it.
struct Moving<'v> {
    span: [f32; 2],
    repeats: bool,
    tracks: Vec<Track<'v>>,
    objects: Vec<Option<Reference>>,
    additive_base: Vec<f32>,
    data: Data<'v>,
    movement: Movement<'v>,
}

#[derive(Clone, Debug, PartialEq)]
enum Movement<'v> {
    // What the engine builds of the curves for its animator.
    Built(Built<'v>),
    // The curves themselves, in the order of the tracks, as a legacy clip has them.
    Keyed(Vec<Keyed<'v>>),
}

impl<'v> AnimationClip<'v> {
    /// The numbers of the classes that [`AnimationClip::read`] reads.
    pub const CLASSES: &'static [i32] = &[74];

    /// Reads `object` as an animation clip of Unity 2018 or later. Returns `None` if it is of another class. Fails with
    /// [`Refused::Unsupported`] for a clip with curves of whole numbers, and for a legacy one whose rotations are compressed or
    /// that goes back and forth.
    pub fn read(object: &Struct<'v>) -> Result<Option<AnimationClip<'v>>, Refused> {
        if object.type_name() != "AnimationClip" {
            return Ok(None);
        }
        let fields = Found::of(object);
        let events = fields.parts("m_Events")?.map(|event| event_of(&event?)).collect::<Result<_, Refused>>()?;
        let Moving { span: [start, stop], repeats, tracks, objects, additive_base, data, movement } = if fields.flag("m_Legacy")? { Moving::keyed(&fields)? } else { Moving::built(&fields)? };
        let clip = AnimationClip { name: fields.text("m_Name")?, sample_rate: fields.float("m_SampleRate")?, start, stop, repeats, tracks, objects, additive_base, events, data, movement };
        let last = clip.stop * clip.sample_rate;
        if !(clip.start <= clip.stop && clip.sample_rate >= 0.0 && last < urtext_motion::MOST_SAMPLES as f32) {
            return Err(Refused::Malformed("an animation's samples"));
        }
        Ok(Some(clip))
    }

    /// Opens the movement. `bytes` are those of [`AnimationClip::data`].
    pub fn clip<'a>(&'a self, bytes: &'a [u8]) -> Result<Clip<'a>, Refused> {
        Clip::open(self, bytes)
    }

    /// Returns the number of samples from second 0 to its end.
    pub fn samples(&self) -> usize {
        (self.stop * self.sample_rate).round().max(0.0) as usize + 1
    }
}

impl<'v> Moving<'v> {
    fn built(fields: &Found<'v>) -> Result<Moving<'v>, Refused> {
        let bindings = fields.part("m_ClipBindingConstant")?;
        let tracks = bindings.parts("genericBindings")?.map(|binding| Track::bound(&binding?)).collect::<Result<Vec<_>, Refused>>()?;
        let muscle = Found::of(&fields.part("m_MuscleClip")?);
        let built = Built::read(&muscle, &tracks)?;
        let base = muscle.packed::<4>("m_ValueArrayReferencePose")?;
        if !base.is_empty() && base.len() != built.width() {
            return Err(Refused::Malformed("m_ValueArrayReferencePose"));
        }
        Ok(Moving {
            span: [muscle.float("m_StartTime")?, muscle.float("m_StopTime")?],
            repeats: muscle.flag("m_LoopTime")?,
            tracks,
            objects: bindings.references("pptrCurveMapping")?,
            additive_base: base.iter().map(|&number| f32::from_le_bytes(number)).collect(),
            data: if fields.has("m_StreamData") { Data::of(fields, &[])? } else { Data::Held(&[]) },
            movement: Movement::Built(built),
        })
    }

    fn keyed(fields: &Found<'v>) -> Result<Moving<'v>, Refused> {
        // Angles have an order of their own in each curve.
        const TRANSFORMS: [(&str, Option<Moves>); 4] = [("m_RotationCurves", Some(Moves::Rotation)), ("m_EulerCurves", None), ("m_PositionCurves", Some(Moves::Translation)), ("m_ScaleCurves", Some(Moves::Scale))];
        if !fields.array("m_CompressedRotationCurves")?.is_empty() {
            return Err(Refused::unsupported("an animation of compressed rotations"));
        }
        let repeats = match fields.whole("m_WrapMode")? {
            2 => true,
            4 => return Err(BACK_AND_FORTH),
            // As the game says, once, or once and then its end.
            0 | 1 | 8 => false,
            _ => return Err(Refused::Malformed("m_WrapMode")),
        };
        let (mut tracks, mut objects, mut curves) = (Vec::new(), Vec::new(), Vec::new());
        let mut add = |track: Track<'v>, keyed: Option<Keyed<'v>>| if let Some(keyed) = keyed {
            tracks.push(track);
            curves.push(keyed);
        };
        for (name, moves) in TRANSFORMS {
            for held in fields.parts(name)? {
                let held = held?;
                let curve = held.part("curve")?;
                let moves = if let Some(moves) = moves { moves } else { Moves::Euler(EulerOrder::of(curve.number("m_RotationOrder")?)?) };
                let track = Track::named(held.text("path")?, moves);
                add(track, Keyed::read(&curve, track.width())?);
            }
        }
        for held in fields.parts("m_FloatCurves")? {
            let held = held?;
            add(property(&held, false)?, Keyed::read(&held.part("curve")?, 1)?);
        }
        for held in fields.parts("m_PPtrCurves")? {
            let held = held?;
            add(property(&held, true)?, Keyed::objects(&held, &mut objects)?);
        }
        let span = curves.iter().map(Keyed::ends).fold([0.0_f32, 0.0], |[start, stop], [first, last]| [start.min(first), stop.max(last)]);
        Ok(Moving { span, repeats, tracks, objects, additive_base: Vec::new(), data: Data::Held(&[]), movement: Movement::Keyed(curves) })
    }
}

fn property<'v>(curve: &Struct<'v>, object: bool) -> Result<Track<'v>, Refused> {
    Ok(Track::named(curve.text("path")?, Moves::property(curve.whole("classID")?, curve.reference("script")?, curve.text("attribute")?, object)))
}

fn event_of<'v>(event: &Struct<'v>) -> Result<Event<'v>, Refused> {
    Ok(Event {
        at: event.float("time")?,
        function: event.text("functionName")?,
        text: event.text("data")?,
        object: event.reference("objectReferenceParameter")?,
        float: event.float("floatParameter")?,
        integer: event.whole("intParameter")?,
    })
}
