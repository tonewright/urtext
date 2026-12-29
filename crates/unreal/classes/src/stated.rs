// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use urtext_cursor::Refused;
use urtext_names::one_name;
use urtext_packages::{Property, Reference, Value};

// What a struct states, looked up by name. A value of another type than asked for is refused as `part`.
#[derive(Clone, Copy)]
pub(crate) struct Stated<'v, 'p> {
    properties: &'v [Property<'p>],
    part: &'static str,
}

impl<'v, 'p> Stated<'v, 'p> {
    pub(crate) fn new(properties: &'v [Property<'p>], part: &'static str) -> Stated<'v, 'p> {
        Stated { properties, part }
    }

    // `value` as what a struct states.
    pub(crate) fn of(value: &'v Value<'p>, part: &'static str) -> Result<Stated<'v, 'p>, Refused> {
        if let Value::Struct(properties) = value { Ok(Stated { properties, part }) } else { Err(Refused::Malformed(part)) }
    }

    pub(crate) fn value(&self, name: &str, index: u32) -> Option<&'v Value<'p>> {
        self.properties.iter().find(|property| property.index == index && one_name(&property.name, name)).map(|property| &property.value)
    }

    // What `read` makes of a value, or `unstated` if the struct leaves it out.
    pub(crate) fn read<T>(&self, name: &str, unstated: T, read: impl FnOnce(&'v Value<'p>) -> Option<T>) -> Result<T, Refused> {
        self.value(name, 0).map_or(Ok(unstated), |value| read(value).ok_or(Refused::Malformed(self.part)))
    }

    pub(crate) fn number(&self, name: &str, unstated: f32) -> Result<f32, Refused> {
        self.read(name, unstated, |value| if let Value::Float(value) = value { Some(*value) } else { None })
    }

    pub(crate) fn name(&self, name: &str) -> Result<&'v str, Refused> {
        self.read(name, "None", |value| if let Value::Name(name) = value { Some(&**name) } else { None })
    }

    pub(crate) fn object(&self, name: &str) -> Result<Option<Reference<'static>>, Refused> {
        self.read(name, None, |value| if let Value::Object(object) = value { Some(object.clone().map(Reference::into_owned)) } else { None })
    }

    pub(crate) fn list(&self, name: &str) -> Result<&'v [Value<'p>], Refused> {
        self.read(name, &[], |value| if let Value::Array(elements) = value { Some(&elements[..]) } else { None })
    }
}
