// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::HashMap;
use std::fmt;
use std::ops::Range;

use urtext_names::folded;

pub(crate) const NONE: u32 = u32::MAX;
// The classes one descends from, deeper than any; those that name each other as parents end here.
const DEEPEST: usize = 256;

/// The properties of every class and struct of a game, and the values of its enumerations, as one `.usmap` file states
/// them.
#[derive(Default)]
pub struct Mappings {
    pub(crate) names: Names,
    pub(crate) structs: Vec<Struct>,
    pub(crate) fields: Vec<Stored>,
    pub(crate) types: Vec<Type>,
    pub(crate) values: Vec<(i64, u32)>,
    // By a name's number: the struct and the enumeration it names.
    pub(crate) struct_of: Vec<u32>,
    pub(crate) enum_of: Vec<Range<u32>>,
    pub(crate) version: Option<i32>,
}

// Every name end to end, and for each text the engine takes for one the first number that has it.
#[derive(Default)]
pub(crate) struct Names {
    pub(crate) text: String,
    pub(crate) ends: Vec<u32>,
    pub(crate) first: HashMap<Box<str>, u32>,
}

pub(crate) struct Struct {
    pub(crate) name: u32,
    pub(crate) parent: u32,
    pub(crate) slots: u16,
    pub(crate) fields: Range<u32>,
}

pub(crate) struct Stored {
    pub(crate) slot: u16,
    pub(crate) len: u8,
    pub(crate) name: u32,
    pub(crate) kind: u32,
}

#[derive(Clone, Copy)]
pub(crate) enum Type {
    Plain(&'static str),
    Struct(u32),
    Enum(u32, u32),
    Array(u32),
    Set(u32),
    Optional(u32),
    Map(u32, u32),
}

impl Names {
    pub(crate) fn get(&self, n: u32) -> &str {
        let n = n as usize;
        let start = n.checked_sub(1).map_or(0, |before| self.ends[before]);
        &self.text[start as usize..self.ends[n] as usize]
    }

    pub(crate) fn find(&self, text: &str) -> Option<u32> {
        self.first.get(&*folded(text)).copied()
    }
}

impl Mappings {
    /// The class or struct named `name`, whatever its case, without the `U`, `A` or `F` the engine's code writes before it
    /// (`Texture2D`).
    pub fn schema(&self, name: &str) -> Option<Schema<'_>> {
        self.schema_of(self.names.find(name)?)
    }

    fn schema_of(&self, name: u32) -> Option<Schema<'_>> {
        let at = *self.struct_of.get(name as usize)?;
        Some(Schema { mappings: self, held: self.structs.get(at as usize)? })
    }

    /// The name of `value` in the enumeration named `name`, without the enumeration's: the first, where it has several, as
    /// the engine writes it.
    pub fn enumerated(&self, name: &str, value: i64) -> Option<&str> {
        self.value_of(self.names.find(name)?, value)
    }

    fn value_of(&self, name: u32, value: i64) -> Option<&str> {
        let values = &self.values[to_usize(self.enum_of.get(name as usize)?)];
        let &(held, name) = values.get(values.partition_point(|&(held, _)| held < value))?;
        (held == value).then(|| self.names.get(name))
    }

    /// The engine's file version the game was made at, where the file states it: Unreal 5's from 1000 on.
    pub fn version(&self) -> Option<i32> {
        self.version
    }

    /// How many classes and structs it holds.
    pub fn len(&self) -> usize {
        self.structs.len()
    }

    /// Whether it holds none.
    pub fn is_empty(&self) -> bool {
        self.structs.is_empty()
    }
}

impl fmt::Debug for Mappings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Mappings({} structs, {} names, version {:?})", self.structs.len(), self.names.ends.len(), self.version)
    }
}

fn to_usize(range: &Range<u32>) -> Range<usize> {
    range.start as usize..range.end as usize
}

/// A class's or a struct's properties, by the number the engine gives each: its own first, then its parent's.
#[derive(Clone, Copy)]
pub struct Schema<'m> {
    mappings: &'m Mappings,
    held: &'m Struct,
}

impl fmt::Debug for Schema<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Schema").finish_non_exhaustive()
    }
}

/// A property a [`Schema`] numbers.
#[derive(Clone, Copy, Debug)]
pub struct Field<'m> {
    /// Its name.
    pub name: &'m str,
    /// Its place in a fixed array of its class (`Layers[4]`), 0 where it is none.
    pub index: u8,
    /// Its type.
    pub kind: Kind<'m>,
}

/// A property's type.
#[derive(Clone, Copy)]
pub struct Kind<'m> {
    mappings: &'m Mappings,
    of: u32,
}

/// What a [`Kind`] is.
#[derive(Clone, Copy, Debug)]
pub enum Shape<'m> {
    /// A type of its own, as the engine names it (`IntProperty`, `ObjectProperty`).
    Plain(&'static str),
    /// A struct, by its name.
    Struct(&'m str),
    /// An enumeration: the number it is written as, and its name.
    Enum(Kind<'m>, &'m str),
    /// An array of these.
    Array(Kind<'m>),
    /// A set of these.
    Set(Kind<'m>),
    /// One of these, or none.
    Optional(Kind<'m>),
    /// A map from the first to the second.
    Map(Kind<'m>, Kind<'m>),
}

impl<'m> Schema<'m> {
    /// Its name.
    pub fn name(&self) -> &'m str {
        self.mappings.names.get(self.held.name)
    }

    /// The class or struct it adds its properties to, where the file holds it.
    pub fn parent(&self) -> Option<Schema<'m>> {
        self.mappings.schema_of(self.held.parent)
    }

    /// The property numbered `slot`; none where no property a package could hold has that number.
    pub fn field(&self, slot: u32) -> Option<Field<'m>> {
        let (mut schema, mut slot) = (*self, slot);
        for _ in 0..DEEPEST {
            match slot.checked_sub(u32::from(schema.held.slots)) {
                None => return schema.own(slot),
                Some(rest) => (schema, slot) = (schema.parent()?, rest),
            }
        }
        None
    }

    fn own(&self, slot: u32) -> Option<Field<'m>> {
        let fields = &self.mappings.fields[to_usize(&self.held.fields)];
        let field = &fields[fields.partition_point(|field| u32::from(field.slot) <= slot).checked_sub(1)?];
        let index = u8::try_from(slot - u32::from(field.slot)).ok().filter(|&index| index < field.len)?;
        Some(Field { name: self.mappings.names.get(field.name), index, kind: Kind { mappings: self.mappings, of: field.kind } })
    }
}

impl<'m> Kind<'m> {
    /// What it is.
    pub fn shape(&self) -> Shape<'m> {
        let kind = |of| Kind { mappings: self.mappings, of };
        let name = |n| if n == NONE { "" } else { self.mappings.names.get(n) };
        match self.mappings.types[self.of as usize] {
            Type::Plain(name) => Shape::Plain(name),
            Type::Struct(n) => Shape::Struct(name(n)),
            Type::Enum(under, n) => Shape::Enum(kind(under), name(n)),
            Type::Array(of) => Shape::Array(kind(of)),
            Type::Set(of) => Shape::Set(kind(of)),
            Type::Optional(of) => Shape::Optional(kind(of)),
            Type::Map(key, value) => Shape::Map(kind(key), kind(value)),
        }
    }

    /// The properties of the struct it is, where it is one the file holds.
    pub fn schema(&self) -> Option<Schema<'m>> {
        match self.mappings.types[self.of as usize] {
            Type::Struct(name) => self.mappings.schema_of(name),
            _ => None,
        }
    }

    /// The name of `value` where it is an enumeration, as [`Mappings::enumerated`] gives it.
    pub fn enumerated(&self, value: i64) -> Option<&'m str> {
        match self.mappings.types[self.of as usize] {
            Type::Enum(_, name) => self.mappings.value_of(name, value),
            _ => None,
        }
    }
}

impl fmt::Debug for Kind<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.shape().fmt(f)
    }
}
