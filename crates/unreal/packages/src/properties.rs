// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::property::{self, Tag};
use crate::{Export, Name, Package, Reference};
use urtext_names::one_name;
use urtext_cursor::{Cursor, Refused};

const NATIVE: [&str; 12] = ["Guid", "Vector", "Vector2D", "Vector4", "Rotator", "Quat", "LinearColor", "Color", "IntPoint", "Box", "SoftObjectPath", "Transform"];
// Deeper than any object's, and shallow enough for a small thread's stack.
const DEEPEST: usize = 64;
// More than any object spells: a reference of four bytes may name a thousand characters.
const MOST_TEXT: usize = 256 << 20;

struct Walk<'p, 'a> {
    package: &'p Package<'a>,
    text: usize,
}

impl Walk<'_, '_> {
    fn took(&mut self, text: usize) -> Result<(), Refused> {
        self.text = self.text.checked_sub(text).ok_or(Refused::Layout("the names an object spells"))?;
        Ok(())
    }

    fn spelled(&mut self, name: Name) -> Result<String, Refused> {
        let text = self.package.spelled(name);
        self.took(text.len())?;
        Ok(text)
    }

    fn reference(&mut self, index: i32) -> Result<Option<Reference>, Refused> {
        let held = self.package.reference(index);
        if let Some(Reference::Imported { class, package, name }) = &held {
            self.took(class.as_ref().map_or(0, String::len) + package.len() + name.len())?;
        }
        Ok(held)
    }
}

/// A property an object states, read by its tag without the class that declares it: its name and its value.
#[derive(Clone, Debug, PartialEq)]
pub struct Property {
    /// Its name, as the engine spells it.
    pub name: String,
    /// Its name as its package stores it.
    pub stored: Name,
    /// What it holds.
    pub value: Value,
}

/// A property's value, as its tag says to read it.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Value {
    /// A boolean.
    Bool(bool),
    /// An integer of any width.
    Int(i64),
    /// A float.
    Float(f32),
    /// A name, or an enumeration's value by its name (`EBlendMode::BLEND_Masked`).
    Name(String),
    /// A string.
    Text(String),
    /// An object, none for null or one the package does not hold.
    Object(Option<Reference>),
    /// An asset named without importing it, by the object's path (`/Game/…/SK_Hat.SK_Hat`).
    Soft(String),
    /// A struct's own properties.
    Struct(Vec<Property>),
    /// An array's elements.
    Array(Vec<Value>),
    /// A value of a kind this reader does not read, by its kind (`MapProperty`, `Vector`).
    Unread(String),
}

/// The properties `export` states in `uexp`, in the order it states them.
pub fn properties(package: &Package, export: &Export, uexp: &[u8]) -> Result<Vec<Property>, Refused> {
    stated(&mut Cursor::new(package.data(export, uexp)?), &mut Walk { package, text: MOST_TEXT })
}

/// The rows of `export`, a data table, in the order it holds them: each its name and its properties.
pub fn rows(package: &Package, export: &Export, uexp: &[u8]) -> Result<Vec<(String, Vec<Property>)>, Refused> {
    let mut c = Cursor::new(package.data(export, uexp)?);
    property::object(&mut c, package, export)?;
    let (count, mut walk) = (c.count()?, Walk { package, text: MOST_TEXT });
    (0..count).map(|_| Ok((walk.spelled(package.name(&mut c)?)?, stated(&mut c, &mut walk)?))).collect()
}

fn stated(c: &mut Cursor, walk: &mut Walk) -> Result<Vec<Property>, Refused> {
    let mut out = Vec::new();
    property::each(c, walk.package, |tag| {
        out.push(Property { name: walk.spelled(tag.name)?, stored: tag.name, value: value(&tag, walk, 0)? });
        Ok(())
    })?;
    Ok(out)
}

/// The value `path` names among `properties`: a property `is` takes for its first step, then a struct's own for each
/// next.
pub fn find<'a, S>(properties: &'a [Property], path: &[S], is: impl Fn(&Property, &S) -> bool + Copy) -> Option<&'a Value> {
    let (first, rest) = path.split_first()?;
    let value = &properties.iter().find(|property| is(property, first))?.value;
    match (rest, value) {
        ([], value) => Some(value),
        (rest, Value::Struct(inner)) => find(inner, rest, is),
        _ => None,
    }
}

fn value(tag: &Tag, walk: &mut Walk, depth: usize) -> Result<Value, Refused> {
    let package = walk.package;
    let kind = package.text(tag.kind);
    let mut c = Cursor::new(tag.value);
    Ok(match kind {
        "BoolProperty" => Value::Bool(tag.flag),
        "StructProperty" => {
            let inner = tag.inner.map(|inner| package.spelled(inner)).unwrap_or_default();
            match depth == DEEPEST || NATIVE.iter().any(|native| one_name(native, &inner)) {
                true => Value::Unread(inner),
                false => {
                    let mut fields = Vec::new();
                    let read = tag.fields(package, |field| {
                        fields.push(Property { name: walk.spelled(field.name)?, stored: field.name, value: value(&field, walk, depth + 1)? });
                        Ok(())
                    });
                    match read {
                        Ok(()) => Value::Struct(fields),
                        Err(_) => Value::Unread(inner),
                    }
                }
            }
        }
        "ArrayProperty" => array(tag, walk, depth)?,
        "ByteProperty" if tag.value.len() == 1 => Value::Int(i64::from(c.u8()?)),
        "ByteProperty" | "EnumProperty" | "NameProperty" => Value::Name(walk.spelled(package.name(&mut c)?)?),
        other => scalar(other, &mut c, walk)?.unwrap_or_else(|| Value::Unread(other.to_string())),
    })
}

fn scalar(kind: &str, c: &mut Cursor, walk: &mut Walk) -> Result<Option<Value>, Refused> {
    let package = walk.package;
    Ok(Some(match kind {
        "IntProperty" => Value::Int(i64::from(c.i32()?)),
        "Int8Property" => Value::Int(i64::from(c.u8()? as i8)),
        "Int16Property" => Value::Int(i64::from(c.i16()?)),
        "UInt16Property" => Value::Int(i64::from(c.u16()?)),
        "UInt32Property" => Value::Int(i64::from(c.u32()?)),
        "Int64Property" => Value::Int(c.i64()?),
        "FloatProperty" => Value::Float(c.f32()?),
        "StrProperty" => Value::Text(c.fstring()?.into_owned()),
        "ObjectProperty" => Value::Object(walk.reference(c.i32()?)?),
        "SoftObjectProperty" => {
            let path = walk.spelled(package.name(c)?)?;
            c.fstring()?;
            Value::Soft(path)
        }
        "NameProperty" | "EnumProperty" => Value::Name(walk.spelled(package.name(c)?)?),
        "BoolProperty" => Value::Bool(c.u8()? != 0),
        _ => return Ok(None),
    }))
}

fn array(tag: &Tag, walk: &mut Walk, depth: usize) -> Result<Value, Refused> {
    let package = walk.package;
    let inner = tag.inner.map(|inner| package.text(inner).to_string()).unwrap_or_default();
    if inner == "StructProperty" {
        let mut elements = Vec::new();
        let read = tag.tagged_elements(package, |element| {
            elements.push(value(&element, walk, depth)?);
            Ok(())
        });
        return Ok(match read {
            Ok(()) => Value::Array(elements),
            Err(_) => Value::Unread("an array of structs".to_string()),
        });
    }
    let mut c = Cursor::new(tag.value);
    let count = c.count()?;
    let mut elements = Vec::new();
    for _ in 0..count {
        match scalar(&inner, &mut c, walk)? {
            Some(element) => elements.push(element),
            None => return Ok(Value::Unread(format!("an array of {inner}"))),
        }
    }
    match c.at() == tag.value.len() {
        true => Ok(Value::Array(elements)),
        false => Err(Refused::Layout("an array's elements")),
    }
}
