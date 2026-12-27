// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use urtext_cursor::Refused;
use urtext_trees::Struct;

use crate::fields::Needs;

/// An object of a scene or a model (`GameObject`). A [`Transform`](crate::Transform) places it, and others draw it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct GameObject<'v> {
    /// Its name.
    pub name: &'v str,
}

impl<'v> GameObject<'v> {
    /// The numbers of the classes that [`GameObject::read`] reads.
    pub const CLASSES: &'static [i32] = &[1];

    /// Reads `object` as an object of a scene. Returns `None` if it is of another class.
    pub fn read(object: &Struct<'v>) -> Result<Option<GameObject<'v>>, Refused> {
        if object.type_name() != "GameObject" {
            return Ok(None);
        }
        Ok(Some(GameObject { name: object.text("m_Name")? }))
    }
}
