// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::Package;
use urtext_cursor::{Cursor, Refused};

/// A bone's rest transform, relative to its parent's, of floats whatever its engine keeps: a rotation as a quaternion `x, y, z, w`, a translation and a
/// scale.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    /// Its rotation, `x, y, z, w`.
    pub rotation: [f32; 4],
    /// Its translation.
    pub translation: [f32; 3],
    /// Its scale.
    pub scale: [f32; 3],
}

/// One bone of a mesh's reference skeleton.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Bone {
    /// Its name.
    pub name: String,
    /// The bone it hangs from, by its place in the skeleton; none for the root.
    pub parent: Option<u16>,
    /// Its rest transform.
    pub pose: Pose,
}

pub(crate) fn read(c: &mut Cursor, package: &Package) -> Result<Vec<Bone>, Refused> {
    let mut bones = Vec::new();
    for _ in 0..c.count()? {
        let name = package.name(c)?;
        let name = package.spelled(name);
        let parent = match c.i32()? {
            -1 => None,
            at => Some(u16::try_from(at).ok().filter(|&at| usize::from(at) < bones.len()).ok_or(Refused::Layout("a bone's parent"))?),
        };
        bones.push(Bone { name: name.into_owned(), parent, pose: Pose { rotation: [0.0; 4], translation: [0.0; 3], scale: [1.0; 3] } });
    }
    if c.count()? != bones.len() {
        return Err(Refused::Layout("a skeleton's poses"));
    }
    for bone in &mut bones {
        let mut floats = [0f32; 10];
        for f in &mut floats {
            *f = package.real(c)?;
        }
        bone.pose = Pose { rotation: [floats[0], floats[1], floats[2], floats[3]], translation: [floats[4], floats[5], floats[6]], scale: [floats[7], floats[8], floats[9]] };
    }
    let names = c.count()?;
    c.skip(names.checked_mul(12).ok_or(Refused::Short)?)?;
    if package.departures().longer_skeletons {
        let more = c.count()?;
        c.skip(more.checked_mul(12).ok_or(Refused::Short)?.checked_add(4).ok_or(Refused::Short)?)?;
    }
    Ok(bones)
}
