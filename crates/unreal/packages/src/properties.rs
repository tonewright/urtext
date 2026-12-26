// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::property;
use crate::stated::Of;
use crate::value::{Value, Walk};
use crate::{Export, Header, Name, Object, Reference};
use std::borrow::Cow;
use urtext_cursor::{Cursor, Refused};
use urtext_names::one_name;

/// A property that an object states: its name and its value.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Property<'p> {
    /// The property's name, as the engine spells it.
    pub name: Cow<'p, str>,
    /// The name as the package stores it, or `None` if it stores none and the game's mappings gave the name.
    pub stored: Option<Name>,
    /// The index in a fixed-size array, such as 2 for `Layers[2]`. It is 0 for a property that is no such array.
    pub index: u32,
    /// The property's value.
    pub value: Value<'p>,
}

/// A data table.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct DataTable<'p> {
    /// The table's rows, in order.
    pub rows: Vec<Row<'p>>,
}

/// A row of a data table.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Row<'p> {
    /// The row's name.
    pub name: Cow<'p, str>,
    /// The properties the row states, in order.
    pub properties: Vec<Property<'p>>,
}

impl<'p> Object<'p> {
    /// Reads the properties that the object states, in order. A value this reader does not know is [`Value::Unread`].
    /// If the package stores no property names, a value of unknown size makes the call fail, as nothing says where it
    /// ends.
    pub fn properties(self) -> Result<Vec<Property<'p>>, Refused> {
        let (package, data) = (self.header(), self.data()?);
        Walk::new(package, data.len()).fields(&mut Cursor::new(data), property::of(package, self.export()), 0)
    }
}

impl<'p> DataTable<'p> {
    /// The classes that [`DataTable::read`] reads.
    pub const CLASSES: &'static [&'static str] = &["DataTable", "CompositeDataTable"];

    /// Reads `object` as a data table. Returns `None` if its class is not one of [`DataTable::CLASSES`].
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
            None if package.unversioned => return Err(Refused::NoLayoutOf(name.to_string())),
            schema => schema,
        },
        _ => None,
    };
    let mut walk = Walk::new(package, data.len());
    (0..c.count()?).map(|_| Ok(Row { name: walk.spelled(package.name(&mut c)?)?, properties: walk.fields(&mut c, Of::structure(schema, ""), 0)? })).collect()
}

/// Returns the value at `path`, or `None` if there is none: the name of each struct to enter, then the property's own,
/// as in `find_value(&stated, &["Filter", "Masks"])`. Names are compared ignoring case.
pub fn find_value<'a, 'p>(properties: &'a [Property<'p>], path: &[&str]) -> Option<&'a Value<'p>> {
    find_value_by(properties, path, |property, name| one_name(&property.name, name))
}

/// Finds a value as [`find_value`] does, with `is` telling whether a property matches a step of `path`. A caller can so
/// compare something other than text, such as [`Property::stored`].
pub fn find_value_by<'a, 'p, S>(properties: &'a [Property<'p>], path: &[S], is: impl Fn(&Property<'p>, &S) -> bool + Copy) -> Option<&'a Value<'p>> {
    let (first, rest) = path.split_first()?;
    let value = &properties.iter().find(|property| is(property, first))?.value;
    match (rest, value) {
        ([], value) => Some(value),
        (rest, Value::Struct(inner)) => find_value_by(inner, rest, is),
        _ => None,
    }
}
