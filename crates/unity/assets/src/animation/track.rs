// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use urtext_cursor::Refused;
use urtext_trees::{Reference, Struct, Value};

use super::built::WHOLE_NUMBERS;
use crate::{SkinnedRenderer, Transform};

const TRANSFORM: i32 = Transform::CLASSES[0];
const SKINNED_RENDERER: i32 = SkinnedRenderer::CLASSES[0];

/// What some numbers of an [`AnimationClip`](crate::AnimationClip) move.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Track<'v> {
    /// The CRC-32 of the path from the animated object down to the one that is moved, or 0 for the animated object itself.
    /// [`Skeleton::joints_of`](crate::Skeleton::joints_of) finds the joint.
    pub path: u32,
    /// The path, if the clip states it, as a legacy one does.
    pub path_name: Option<&'v str>,
    /// What of the object it moves.
    pub moves: Moves<'v>,
}

/// What a [`Track`] moves.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub enum Moves<'v> {
    /// The object's rotation, as a quaternion `x, y, z, w`.
    Rotation,
    /// The object's translation.
    Translation,
    /// The object's scale.
    Scale,
    /// The object's rotation, as angles in degrees around X, Y and Z.
    Euler(EulerOrder),
    /// The weight of a blend shape, by its [hash](crate::Shape::hash).
    Shape(u32),
    /// One number of something else.
    Property(Property<'v>),
}

/// The order in which the rotations around the three axes are applied.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum EulerOrder {
    Xyz,
    Xzy,
    Yzx,
    Yxz,
    Zxy,
    Zyx,
}

/// A property of a component that a [`Track`] moves.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Property<'v> {
    /// The number of the component's class.
    pub class: i32,
    /// The script of the component, if it has one.
    pub script: Option<Reference>,
    /// The property's name, if the clip states it, as a legacy one does.
    pub name: Option<&'v str>,
    /// Which property it is, in the way that `kind` says. It is the CRC-32 of the name if that is 0.
    pub id: u32,
    /// How the engine tells the property (`customType`). It has a kind for what a component does not hold as a field, such as a
    /// material's colour or the muscles of a humanoid.
    pub kind: u32,
    /// Whether it is a reference to an object. Its number is then an index in
    /// [`AnimationClip::objects`](crate::AnimationClip::objects).
    pub object: bool,
}

impl<'v> Track<'v> {
    /// The number of numbers it has: four for a rotation, three for a translation, a scale or angles, and one for the others.
    pub fn width(&self) -> usize {
        match self.moves {
            Moves::Rotation => 4,
            Moves::Translation | Moves::Scale | Moves::Euler(_) => 3,
            Moves::Shape(_) | Moves::Property(_) => 1,
        }
    }

    // Whether it moves a joint.
    pub(super) fn is_posed(&self) -> bool {
        !matches!(self.moves, Moves::Shape(_) | Moves::Property(_))
    }

    // `binding` is a `GenericBinding`.
    pub(super) fn bound(binding: &Struct<'v>) -> Result<Track<'v>, Refused> {
        // The numbers that the engine gives the parts of a transform, and its kind for a blend shape.
        const TRANSLATION: u32 = 1;
        const ROTATION: u32 = 2;
        const SCALE: u32 = 3;
        const EULER: u32 = 4;
        const SHAPE: u32 = 20;
        const REFUSED: Refused = Refused::Malformed("genericBindings");
        let (mut path, mut property) = (None, Property { class: 0, script: None, name: None, id: 0, kind: 0, object: false });
        for (name, value) in binding.fields() {
            let number = || if let Value::Unsigned(n) = value { u32::try_from(n).map_err(|_| REFUSED) } else { Err(REFUSED) };
            match (name, value) {
                ("path", _) => path = Some(number()?),
                ("attribute", _) => property.id = number()?,
                ("script", Value::Object(script)) => property.script = script,
                ("typeID", Value::Int(class)) => property.class = class.try_into().map_err(|_| REFUSED)?,
                ("customType", _) => property.kind = number()?,
                ("isPPtrCurve", _) => property.object = number()? != 0,
                ("isIntCurve", _) if number()? != 0 => return Err(WHOLE_NUMBERS),
                // The second says that the property lies in an object that a script holds.
                ("isIntCurve" | "isSerializeReferenceCurve", _) => {}
                ("script" | "typeID", _) => return Err(REFUSED),
                (name, _) => return Err(Refused::Unsupported(format!("an animation whose bindings have a field {name}").into())),
            }
        }
        let moves = match (property.class, property.id, property.kind) {
            (TRANSFORM, TRANSLATION, _) => Moves::Translation,
            (TRANSFORM, ROTATION, _) => Moves::Rotation,
            (TRANSFORM, SCALE, _) => Moves::Scale,
            (TRANSFORM, EULER, order) => Moves::Euler(EulerOrder::of(order)?),
            (TRANSFORM, ..) => return Err(REFUSED),
            (SKINNED_RENDERER, shape, SHAPE) => Moves::Shape(shape),
            _ => Moves::Property(property),
        };
        Ok(Track { path: path.ok_or(REFUSED)?, path_name: None, moves })
    }

    pub(super) fn named(path: &'v str, moves: Moves<'v>) -> Track<'v> {
        Track { path: crc32fast::hash(path.as_bytes()), path_name: Some(path), moves }
    }
}

impl<'v> Moves<'v> {
    pub(super) fn property(class: i32, script: Option<Reference>, name: &'v str, object: bool) -> Moves<'v> {
        match name.strip_prefix("blendShape.") {
            Some(shape) if class == SKINNED_RENDERER => Moves::Shape(crc32fast::hash(shape.as_bytes())),
            _ => Moves::Property(Property { class, script, name: Some(name), id: crc32fast::hash(name.as_bytes()), kind: 0, object }),
        }
    }
}

impl EulerOrder {
    pub(super) fn of(number: u32) -> Result<EulerOrder, Refused> {
        const ORDERS: [EulerOrder; 6] = [EulerOrder::Xyz, EulerOrder::Xzy, EulerOrder::Yzx, EulerOrder::Yxz, EulerOrder::Zxy, EulerOrder::Zyx];
        ORDERS.get(number as usize).copied().ok_or(Refused::Malformed("the order of rotations"))
    }

    /// Returns the quaternion `x, y, z, w` of three `angles` in degrees.
    pub fn quaternion(self, angles: [f32; 3]) -> [f32; 4] {
        let [first, second, third] = match self {
            EulerOrder::Xyz => [0, 1, 2],
            EulerOrder::Xzy => [0, 2, 1],
            EulerOrder::Yzx => [1, 2, 0],
            EulerOrder::Yxz => [1, 0, 2],
            EulerOrder::Zxy => [2, 0, 1],
            EulerOrder::Zyx => [2, 1, 0],
        }
        .map(|axis| {
            let (sin, cos) = (angles[axis].to_radians() / 2.0).sin_cos();
            let mut around = [0.0, 0.0, 0.0, cos];
            around[axis] = sin;
            around
        });
        times(third, times(second, first))
    }
}

// The rotation `b`, and then `a`.
fn times([ax, ay, az, aw]: [f32; 4], [bx, by, bz, bw]: [f32; 4]) -> [f32; 4] {
    [aw * bx + ax * bw + ay * bz - az * by, aw * by - ax * bz + ay * bw + az * bx, aw * bz + ax * by - ay * bx + az * bw, aw * bw - ax * bx - ay * by - az * bz]
}
