// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use urtext_cursor::Refused;
use urtext_trees::{Array, Reference, Struct, Value};

use crate::fields::{Found, Needs};

/// What a game loads from an archive by path (`AssetBundle`).
#[derive(Clone, Debug)]
pub struct AssetBundle<'v> {
    container: Array<'v>,
}

impl<'v> AssetBundle<'v> {
    /// The numbers of the classes that [`AssetBundle::read`] reads.
    pub const CLASSES: &'static [i32] = &[142];

    /// Reads `object` as an asset bundle. Returns `None` if it is of another class.
    pub fn read(object: &Struct<'v>) -> Result<Option<AssetBundle<'v>>, Refused> {
        if object.type_name() != "AssetBundle" {
            return Ok(None);
        }
        Ok(Some(AssetBundle { container: object.array("m_Container")? }))
    }

    /// Returns each path, and the asset that lies there.
    pub fn assets(&self) -> impl Iterator<Item = Result<(&'v str, Option<Reference>), Refused>> + use<'v> {
        self.container.iter().map(|pair| {
            let Value::Struct(pair) = pair else { return Err(Refused::Malformed("m_Container")) };
            let pair = Found::of(&pair);
            Ok((pair.text("first")?, pair.part("second")?.reference("asset")?))
        })
    }
}
