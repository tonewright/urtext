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
use urtext_trees::{Reference, Struct, Value};

use crate::fields::{Found, Needs};
use crate::Data;
use built::Built;
use keyed::Keyed;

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
    pub reference: Vec<f32>,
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
    /// that has a curve which goes back and forth.
    pub fn read(object: &Struct<'v>) -> Result<Option<AnimationClip<'v>>, Refused> {
        if object.type_name() != "AnimationClip" {
            return Ok(None);
        }
        let fields = Found::of(object);
        let events = fields.parts("m_Events")?.map(|event| event_of(&event?)).collect::<Result<_, Refused>>()?;
        let mut clip = AnimationClip {
            name: fields.text("m_Name")?,
            sample_rate: fields.float("m_SampleRate")?,
            start: 0.0,
            stop: 0.0,
            repeats: false,
            tracks: Vec::new(),
            objects: Vec::new(),
            reference: Vec::new(),
            events,
            data: Data::Held(&[]),
            movement: Movement::Keyed(Vec::new()),
        };
        if fields.flag("m_Legacy")? { clip.keyed(&fields)? } else { clip.built(object, &fields)? }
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

    fn built(&mut self, object: &Struct<'v>, fields: &Found<'v>) -> Result<(), Refused> {
        let bindings = fields.part("m_ClipBindingConstant")?;
        self.tracks = bindings.parts("genericBindings")?.map(|binding| Track::bound(&binding?)).collect::<Result<_, Refused>>()?;
        self.objects = bindings.references("pptrCurveMapping")?;
        let muscle = Found::of(&fields.part("m_MuscleClip")?);
        (self.start, self.stop, self.repeats) = (muscle.float("m_StartTime")?, muscle.float("m_StopTime")?, muscle.flag("m_LoopTime")?);
        let built = Built::read(&muscle, &self.tracks)?;
        let reference = muscle.packed::<4>("m_ValueArrayReferencePose")?;
        if !reference.is_empty() && reference.len() != built.width() {
            return Err(Refused::Malformed("m_ValueArrayReferencePose"));
        }
        self.reference = reference.iter().map(|&number| f32::from_le_bytes(number)).collect();
        if fields.has("m_StreamData") {
            self.data = Data::of(object, &[])?;
        }
        self.movement = Movement::Built(built);
        Ok(())
    }

    fn keyed(&mut self, fields: &Found<'v>) -> Result<(), Refused> {
        const REPEATS: i64 = 2;
        // Angles have an order of their own in each curve.
        const TRANSFORMS: [(&str, Option<Moves>); 4] = [("m_RotationCurves", Some(Moves::Rotation)), ("m_EulerCurves", None), ("m_PositionCurves", Some(Moves::Translation)), ("m_ScaleCurves", Some(Moves::Scale))];
        if !fields.array("m_CompressedRotationCurves")?.is_empty() {
            return Err(Refused::unsupported("an animation of compressed rotations"));
        }
        self.repeats = matches!(fields.need("m_WrapMode")?, Value::Int(REPEATS));
        let mut curves = Vec::new();
        let mut add = |track: Track<'v>, keyed: Option<Keyed<'v>>| if let Some(keyed) = keyed {
            self.tracks.push(track);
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
            add(property(&held, true)?, Keyed::objects(&held, &mut self.objects)?);
        }
        (self.start, self.stop) = curves.iter().map(Keyed::ends).fold((0.0, 0.0), |(start, stop): (f32, f32), [first, last]| (start.min(first), stop.max(last)));
        self.movement = Movement::Keyed(curves);
        Ok(())
    }
}

fn property<'v>(curve: &Struct<'v>, object: bool) -> Result<Track<'v>, Refused> {
    let class = i32::try_from(curve.number("classID")?).map_err(|_| Refused::Malformed("classID"))?;
    Ok(Track::named(curve.text("path")?, Moves::property(class, curve.reference("script")?, curve.text("attribute")?, object)))
}

fn event_of<'v>(event: &Struct<'v>) -> Result<Event<'v>, Refused> {
    let Value::Int(integer) = event.need("intParameter")? else { return Err(Refused::Malformed("intParameter")) };
    Ok(Event {
        at: event.float("time")?,
        function: event.text("functionName")?,
        text: event.text("data")?,
        object: event.reference("objectReferenceParameter")?,
        float: event.float("floatParameter")?,
        integer: integer.try_into().map_err(|_| Refused::Malformed("intParameter"))?,
    })
}
