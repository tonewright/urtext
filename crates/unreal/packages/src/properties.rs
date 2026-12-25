// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::property;
use crate::stated::Of;
use crate::value::{Value, Walk};
use crate::{Export, Name, Package, Reference};
use std::borrow::Cow;
use urtext_cursor::{Cursor, Refused};

/// A property an object states: its name and its value.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Property<'p> {
    /// Its name, as the engine spells it.
    pub name: Cow<'p, str>,
    /// Its name as its package stores it; none where the package keeps no property's name and its game's mappings gave it.
    pub stored: Option<Name>,
    /// Its place in a fixed array of its class, as its third where only `Layers[2]` is stated; 0 where it is in none.
    pub index: u32,
    /// What it holds.
    pub value: Value<'p>,
}

/// The properties `export` states in `uexp`, in the order it states them. Where its package keeps their names, one of a kind
/// not read is [`Value::Unread`]; where it does not, nothing says where such a one ends, and all are refused.
pub fn properties<'p>(package: &'p Package, export: &Export, uexp: &[u8]) -> Result<Vec<Property<'p>>, Refused> {
    let data = package.data(export, uexp)?;
    Walk::new(package, data.len()).fields(&mut Cursor::new(data), property::of(package, export), 0)
}

/// A row of a data table: its name and what it holds.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Row<'p> {
    /// Its name.
    pub name: Cow<'p, str>,
    /// What it holds, in the order it states it.
    pub properties: Vec<Property<'p>>,
}

/// The rows of `export`, a data table, in the order it holds them.
pub fn rows<'p>(package: &'p Package, export: &Export, uexp: &[u8]) -> Result<Vec<Row<'p>>, Refused> {
    let data = package.data(export, uexp)?;
    let (mut c, mut row) = (Cursor::new(data), None);
    property::tagged(&mut c, package, export, |tag| {
        if tag.is(package, "RowStruct") {
            row = package.reference(tag.object()?);
        }
        Ok(())
    })?;
    let schema = match &row {
        Some(Reference::Imported { name, .. }) => package.mappings.and_then(|mappings| mappings.schema(name)),
        _ => None,
    };
    let mut walk = Walk::new(package, data.len());
    (0..c.count()?).map(|_| Ok(Row { name: walk.spelled(package.name(&mut c)?)?, properties: walk.fields(&mut c, Of { schema, object: false }, 0)? })).collect()
}

/// The value `path` names among `properties`: a property `is` takes for its first step, then a struct's own for each
/// next.
pub fn find<'a, 'p, S>(properties: &'a [Property<'p>], path: &[S], is: impl Fn(&Property<'p>, &S) -> bool + Copy) -> Option<&'a Value<'p>> {
    let (first, rest) = path.split_first()?;
    let value = &properties.iter().find(|property| is(property, first))?.value;
    match (rest, value) {
        ([], value) => Some(value),
        (rest, Value::Struct(inner)) => find(inner, rest, is),
        _ => None,
    }
}
