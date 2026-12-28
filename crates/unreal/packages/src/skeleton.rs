// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::{property, Header, Object};
use urtext_cursor::{Cursor, Refused};

/// A bone's rest transform, relative to its parent. The numbers are `f32` even if the engine stores them as doubles.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    /// The rotation, as a quaternion `x, y, z, w`.
    pub rotation: [f32; 4],
    /// The translation, in centimetres.
    pub translation: [f32; 3],
    /// The scale along each axis.
    pub scale: [f32; 3],
}

/// One bone of a mesh's reference skeleton.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Bone {
    /// The bone's name.
    pub name: String,
    /// The index of its parent in the skeleton, or `None` for the root.
    pub parent: Option<u16>,
    /// The bone's rest transform.
    pub pose: Pose,
}

/// A cooked `USkeleton`: the bones that animations made for it move.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Skeleton {
    /// The bones, parents before children. A mesh made for the skeleton has some of them, in an order of its own.
    pub bones: Vec<Bone>,
}

impl Skeleton {
    /// The classes that [`Skeleton::read`] reads.
    pub const CLASSES: &[&str] = &["Skeleton"];

    /// Reads `object` as a skeleton. Returns `None` if it is of another class.
    pub fn read(object: Object) -> Result<Option<Skeleton>, Refused> {
        if !object.is_a(Skeleton::CLASSES) {
            return Ok(None);
        }
        let (package, mut c) = (object.header(), Cursor::new(object.data()?));
        property::object(&mut c, package, object.export())?;
        Ok(Some(Skeleton { bones: read(&mut c, package)? }))
    }
}

pub(crate) fn read(c: &mut Cursor, package: &Header) -> Result<Vec<Bone>, Refused> {
    let mut bones = Vec::new();
    for _ in 0..c.count()? {
        let name = package.name(c)?;
        let name = package.spelled(name);
        let parent = match c.i32()? {
            -1 => None,
            at => Some(u16::try_from(at).ok().filter(|&at| usize::from(at) < bones.len()).ok_or(Refused::Malformed("a bone's parent"))?),
        };
        bones.push(Bone { name: name.into_owned(), parent, pose: Pose { rotation: [0.0; 4], translation: [0.0; 3], scale: [1.0; 3] } });
    }
    if c.count()? != bones.len() {
        return Err(Refused::Malformed("a skeleton's poses"));
    }
    for bone in &mut bones {
        let mut floats = [0f32; 10];
        for f in &mut floats {
            *f = package.real(c)?;
        }
        bone.pose = Pose { rotation: [floats[0], floats[1], floats[2], floats[3]], translation: [floats[4], floats[5], floats[6]], scale: [floats[7], floats[8], floats[9]] };
    }
    c.list(12)?;
    if package.departures.longer_skeletons {
        c.list(12)?;
        c.skip(4)?;
    }
    Ok(bones)
}
