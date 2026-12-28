// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::{Clip, Event, Timed, REFUSED};
use crate::bulk::{bulk, Place};
use crate::object::Located;
use crate::{property, stripped, Header, Object, Reference, Value};
use std::borrow::Cow;
use urtext_cursor::{Cursor, Refused};
use urtext_fields::Fields;
use urtext_names::enumerated;

const GUID: usize = 16;
// More than any face has. A curve's name takes 8 bytes of the file, and up to a thousand once read.
const MOST_CURVES: usize = 1 << 14;

/// A cooked `UAnimSequence`: how the bones of a skeleton move, and the curves and events beside them.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct AnimSequence<'p> {
    /// The skeleton that it moves, usually an object of another package.
    pub skeleton: Option<Reference<'p>>,
    /// How long it plays, in seconds.
    pub length: f32,
    /// How many times as fast as its length says the engine plays it.
    pub rate: f32,
    /// How its poses are added to another animation's. `None` if they are whole poses.
    pub additive: Option<Additive>,
    /// The bones that it moves, as indices in the [skeleton](crate::Skeleton)'s bones.
    pub bones: Vec<u16>,
    /// The names of its curves. A curve moves a morph target or a material's parameter of the same name, or is read by
    /// the game.
    pub curves: Vec<Cow<'p, str>>,
    /// Its events, in the order it lists them.
    pub events: Vec<Event<'p>>,
    /// Where the packed movement of the bones lies.
    pub place: Place,
    codec: Cow<'p, str>,
    curve_codec: Cow<'p, str>,
    curve_bytes: &'p [u8],
}

/// How the poses of an additive animation are added to a pose. Each holds the difference from a pose that the
/// animation's author chose: a rotation to apply after the pose's own, a translation to add, and by how much a scale of
/// one grows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Additive {
    /// Each bone's difference is in the space of its parent.
    Local,
    /// The rotations are in the space of the whole mesh.
    MeshSpace,
}

impl<'p> AnimSequence<'p> {
    /// The classes that [`AnimSequence::read`] reads.
    pub const CLASSES: &'static [&'static str] = &["AnimSequence"];

    /// Reads `object` as an animation sequence. Returns `None` if it is of another class. Fails with
    /// [`Refused::Version`] for any engine but Unreal 4.26 and 4.27, and with [`Refused::Unsupported`] if the sequence is
    /// not cooked.
    pub fn read(object: Object<'p>) -> Result<Option<AnimSequence<'p>>, Refused> {
        if !object.is_a(AnimSequence::CLASSES) {
            return Ok(None);
        }
        let (package, Located { data, at, .. }) = (object.header(), object.located()?);
        package.last_four()?;
        let (mut c, mut timed, mut additive) = (Cursor::new(data), Timed::UNSTATED, None);
        property::tagged(&mut c, package, object.export(), |tag| {
            if !timed.takes(&tag, package)? && tag.is(package, "AdditiveAnimType") {
                additive = added(tag.value(package)?)?;
            }
            Ok(())
        })?;
        c.skip(GUID)?;
        if !stripped::read(&mut c)?.editor || !c.bool()? {
            return Err(Refused::unsupported("an animation that is not cooked"));
        }
        // The size of the movement before it was packed.
        c.skip(4)?;
        let bones = c.elements(4)?.1.as_chunks().0.iter().map(|&bone| u16::try_from(i32::from_le_bytes(bone)).map_err(|_| Refused::Malformed("an animated bone")));
        let bones = bones.collect::<Result<_, Refused>>()?;
        let curves = curves(&mut c, package)?;
        // Not a count, as these bytes may lie in another file.
        let size = usize::try_from(c.i32()?).map_err(|_| Refused::Malformed("an animation's size"))?;
        let place = match c.bool()? {
            true => bulk(&mut c, package, at)?,
            false => {
                let place = Place::Uexp(at + c.at() as u64, size as u64);
                c.skip(size)?;
                place
            }
        };
        let (codec, curve_codec) = (c.named()?, c.named()?);
        let curve_bytes = c.elements(1)?.1;
        let Timed { skeleton, length, rate, events } = timed;
        Ok(Some(AnimSequence { skeleton, length, rate, additive, bones, curves, events, place, codec, curve_codec, curve_bytes }))
    }

    /// Opens the movement. `bytes` are those at [`AnimSequence::place`]. Fails with [`Refused::Unsupported`], naming the
    /// codec, if the bones or the curves are packed by another one than ACL.
    pub fn clip<'a>(&'a self, bytes: &'a [u8]) -> Result<Clip<'a>, Refused> {
        Clip::open([bytes, self.curve_bytes], [&self.codec, &self.curve_codec], &self.bones, self.curves.len(), self.additive.is_some())
    }
}

fn added(kind: Option<Value>) -> Result<Option<Additive>, Refused> {
    match kind {
        None => Ok(None),
        Some(Value::Name(kind)) => match enumerated(&kind) {
            "AAT_None" => Ok(None),
            "AAT_LocalSpaceBase" => Ok(Some(Additive::Local)),
            "AAT_RotationOffsetMeshSpace" => Ok(Some(Additive::MeshSpace)),
            _ => Err(REFUSED),
        },
        Some(_) => Err(REFUSED),
    }
}

fn curves<'p>(c: &mut Cursor, package: &'p Header) -> Result<Vec<Cow<'p, str>>, Refused> {
    let count = c.count()?;
    if count > MOST_CURVES {
        return Err(Refused::Malformed("an animation's curves"));
    }
    (0..count).map(|_| package.name(c).map(|name| package.spelled(name))).collect()
}
