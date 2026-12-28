// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use urtext_cursor::Refused;
use urtext_trees::{Reference, Struct, Value};

use crate::fields::Needs;

/// The place of an object, relative to its parent.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    /// The rotation, as a quaternion `x, y, z, w`.
    pub rotation: [f32; 4],
    /// The translation, in the engine's left-handed space with Y up.
    pub translation: [f32; 3],
    /// The scale along each axis.
    pub scale: [f32; 3],
}

/// What places an object in a scene or a model (`Transform`). A bone is one.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Transform {
    /// The [`GameObject`](crate::GameObject) it places, which has its name.
    pub object: Option<Reference>,
    /// The transform it moves with, or `None` for a root.
    pub parent: Option<Reference>,
    /// Its place.
    pub pose: Pose,
}

impl Transform {
    /// The numbers of the classes that [`Transform::read`] reads. The second is that of a user interface.
    pub const CLASSES: &[i32] = &[4, 224];

    /// Reads `object` as a transform. Returns `None` if it is of another class.
    pub fn read(object: &Struct) -> Result<Option<Transform>, Refused> {
        if !matches!(object.type_name(), "Transform" | "RectTransform") {
            return Ok(None);
        }
        let pose = Pose { rotation: numbers(object, "m_LocalRotation")?, translation: numbers(object, "m_LocalPosition")?, scale: numbers(object, "m_LocalScale")? };
        Ok(Some(Transform { object: object.reference("m_GameObject")?, parent: object.reference("m_Father")?, pose }))
    }
}

fn numbers<const N: usize>(object: &Struct, name: &'static str) -> Result<[f32; N], Refused> {
    let (mut all, mut values) = ([0.0; N], object.part(name)?.fields());
    for number in &mut all {
        let Some((_, Value::Float(value))) = values.next() else { return Err(Refused::Malformed(name)) };
        *number = value;
    }
    Ok(all)
}
