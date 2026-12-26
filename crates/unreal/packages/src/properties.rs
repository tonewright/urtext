// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::property;
use crate::stated::Of;
use crate::value::{Value, Walk};
use crate::{Export, Header, Name, Object, Reference};
use std::borrow::Cow;
use urtext_cursor::{Cursor, Refused};
use urtext_names::one_name;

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

/// A data table: its rows, in their order.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct DataTable<'p> {
    /// Its rows.
    pub rows: Vec<Row<'p>>,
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

impl<'p> Object<'p> {
    /// The properties it states, in the order it states them. Where its package keeps their names, one of a kind not read is
    /// [`Value::Unread`]; where it does not, nothing says where such a one ends, and all are refused.
    pub fn properties(self) -> Result<Vec<Property<'p>>, Refused> {
        let (package, data) = (self.header(), self.data()?);
        Walk::new(package, data.len()).fields(&mut Cursor::new(data), property::of(package, self.export()), 0)
    }
}

impl<'p> DataTable<'p> {
    /// The classes it is read from.
    pub const CLASSES: &'static [&'static str] = &["DataTable", "CompositeDataTable"];

    /// The data table `object` is; none where it is none.
    pub fn read(object: Object<'p>) -> Result<Option<DataTable<'p>>, Refused> {
        match object.is_a(DataTable::CLASSES) {
            true => Ok(Some(DataTable { rows: rows(object.header(), object.export(), object.data()?)? })),
            false => Ok(None),
        }
    }
}

fn rows<'p>(package: &'p Header, export: &Export, data: &[u8]) -> Result<Vec<Row<'p>>, Refused> {
    let (mut c, mut row) = (Cursor::new(data), None);
    property::tagged(&mut c, package, export, |tag| {
        if tag.is(package, "RowStruct") {
            row = package.reference(tag.object()?);
        }
        Ok(())
    })?;
    let schema = match (&row, package.mappings) {
        (Some(Reference::Imported { name, .. }), Some(mappings)) => match mappings.schema(name) {
            None if package.unversioned => return Err(Refused::Unmapped(name.to_string())),
            schema => schema,
        },
        _ => None,
    };
    let mut walk = Walk::new(package, data.len());
    (0..c.count()?).map(|_| Ok(Row { name: walk.spelled(package.name(&mut c)?)?, properties: walk.fields(&mut c, Of::structure(schema, ""), 0)? })).collect()
}

/// The value `path` names among `properties`, a name for each struct it lies in and then its own, compared as the engine
/// does: `find_value(&stated, &["Filter", "Masks"])`.
pub fn find_value<'a, 'p>(properties: &'a [Property<'p>], path: &[&str]) -> Option<&'a Value<'p>> {
    find_value_by(properties, path, |property, name| one_name(&property.name, name))
}

/// [`find_value`] by what a caller knows its steps by, as the names its package stores: a property `is` takes for its first
/// step, then a struct's own for each next.
pub fn find_value_by<'a, 'p, S>(properties: &'a [Property<'p>], path: &[S], is: impl Fn(&Property<'p>, &S) -> bool + Copy) -> Option<&'a Value<'p>> {
    let (first, rest) = path.split_first()?;
    let value = &properties.iter().find(|property| is(property, first))?.value;
    match (rest, value) {
        ([], value) => Some(value),
        (rest, Value::Struct(inner)) => find_value_by(inner, rest, is),
        _ => None,
    }
}
