// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::native::Native;
use crate::stated::{each, head, Held, Marks, Of, Stated};
use crate::text::text;
use crate::typed::{Kind, Nodes, Shape};
use crate::{Name, Package, Property, Reference};
use urtext_cursor::{Cursor, Refused};

// Deeper than any object's, and shallow enough for a small thread's stack.
const DEEPEST: usize = 64;
// What a value is read into is held to a bound, as a byte may state seven properties of zero, and a reference of four bytes
// name a thousand characters: to so much for each byte of its object, and to a quarter of a gigabyte but for an object that
// long that it could not fit.
const MOST_A_BYTE: usize = 2048;
const MOST: usize = 256 << 20;
const MOST_A_BYTE_OF_LONG: usize = 64;
const LEAST: usize = 1 << 20;
// What the system adds to each text it keeps.
const KEPT: usize = 16;
const PATHS_IN_TWO: i32 = 1007;
const PATHS_IN_UTF8: i32 = 1018;

/// A property's value, as its tag or its game's mappings say to read it.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Value {
    /// A boolean.
    Bool(bool),
    /// An integer of any width, but an unsigned one of eight bytes.
    Int(i64),
    /// An unsigned integer of eight bytes.
    Unsigned(u64),
    /// A float.
    Float(f32),
    /// A float of eight bytes.
    Double(f64),
    /// A name, or an enumeration's value by its name (`EBlendMode::BLEND_Masked`).
    Name(String),
    /// A string, or a text as its author wrote it before any translation, or the pattern it is made by.
    Text(String),
    /// An object, none for null or one the package does not hold.
    Object(Option<Reference>),
    /// An asset named without importing it, by the object's path (`/Game/…/SK_Hat.SK_Hat`).
    Soft(String),
    /// A struct's own properties.
    Struct(Vec<Property>),
    /// An array's or a set's elements.
    Array(Vec<Value>),
    /// An array's elements where each is a byte.
    Bytes(Vec<u8>),
    /// A map's keys, each with its value.
    Map(Vec<(Value, Value)>),
    /// What may be there or not.
    Optional(Option<Box<Value>>),
    /// A value of a kind this reader does not read, by its kind (`DelegateProperty`, `LinearColor`).
    Unread(String),
}

/// Reads values, or passes over them, and holds what they take to a bound.
pub(crate) struct Walk<'p, 'a> {
    pub(crate) package: &'p Package<'a>,
    keep: bool,
    left: usize,
}

impl<'p, 'a> Walk<'p, 'a> {
    pub(crate) fn new(package: &'p Package<'a>, len: usize) -> Self {
        Walk { package, keep: true, left: len.saturating_mul(MOST_A_BYTE).saturating_add(LEAST).min(MOST.max(len.saturating_mul(MOST_A_BYTE_OF_LONG))) }
    }

    /// What passes over values and makes none.
    pub(crate) fn passing(package: &'p Package<'a>) -> Self {
        Walk { package, keep: false, left: MOST }
    }

    fn took(&mut self, bytes: usize) -> Result<(), Refused> {
        self.left = self.left.checked_sub(bytes).ok_or(Refused::Layout("what an object is read into"))?;
        Ok(())
    }

    fn kept(&self, value: impl FnOnce() -> Value) -> Value {
        if self.keep { value() } else { Value::Bool(false) }
    }

    // `value` at the end of `held`, the room it is given counted.
    fn add<T>(&mut self, held: &mut Vec<T>, value: T) -> Result<(), Refused> {
        if !self.keep {
            return Ok(());
        }
        if held.len() == held.capacity() {
            let more = held.len().max(1);
            self.took(more * size_of::<T>())?;
            held.reserve_exact(more);
        }
        held.push(value);
        Ok(())
    }

    fn worded(&mut self, text: String) -> Result<String, Refused> {
        self.took(text.len() + KEPT)?;
        Ok(text)
    }

    fn unread(&mut self, kind: Kind) -> Result<Value, Refused> {
        if self.keep { Ok(Value::Unread(self.worded(kind.called())?)) } else { Ok(Value::Bool(false)) }
    }

    pub(crate) fn spelled(&mut self, name: Name) -> Result<String, Refused> {
        let text = self.package.spelled(name);
        self.worded(text)
    }

    pub(crate) fn fields(&mut self, c: &mut Cursor, of: Of, depth: usize) -> Result<Vec<Property>, Refused> {
        let mut out = Vec::new();
        each(c, self.package, of, &mut |c, stated| {
            // Its tag has said where it ends.
            if !self.keep && matches!(stated.held, Held::Whole(..)) {
                return Ok(());
            }
            let value = self.held(c, &stated, depth)?;
            if self.keep {
                let name = self.worded(stated.name.spelled(self.package))?;
                self.add(&mut out, Property { name, stored: stated.name.stored(), index: stated.index, value })?;
            }
            Ok(())
        })?;
        Ok(out)
    }

    fn held(&mut self, c: &mut Cursor, stated: &Stated, depth: usize) -> Result<Value, Refused> {
        match stated.held {
            Held::Zero => self.zero(stated.kind),
            Held::Next => self.next(c, stated.kind, depth),
            Held::Whole(_, Marks { truth, .. }) if matches!(stated.kind.shape(), Shape::Plain("BoolProperty")) => Ok(Value::Bool(truth)),
            Held::Whole(bytes, marks) => {
                let mut own = Cursor::new(bytes);
                // A tag says where its value ends: one not understood is left unread, and what follows it is not.
                match self.read(&mut own, stated.kind, depth) {
                    Ok(value) if own.left() == 0 && !untold(stated.kind, &value, marks.native) => Ok(value),
                    _ => self.unread(stated.kind),
                }
            }
        }
    }

    /// Reads a value of a property that no tag states: an enumeration's is the number it is there, and a name in any other.
    pub(crate) fn next(&mut self, c: &mut Cursor, kind: Kind, depth: usize) -> Result<Value, Refused> {
        match kind.shape() {
            Shape::Enum(Some(under), name) => match self.read(c, under, depth + 1)? {
                Value::Int(value) => self.enumerated(kind, name, value),
                // One of eight bytes, the mappings' numbers being signed.
                Value::Unsigned(value) => self.enumerated(kind, name, value as i64),
                other => Ok(other),
            },
            _ => self.read(c, kind, depth),
        }
    }

    fn zero(&mut self, kind: Kind) -> Result<Value, Refused> {
        Ok(match kind.shape() {
            Shape::Plain("BoolProperty") => Value::Bool(false),
            Shape::Plain("FloatProperty") => Value::Float(0.0),
            Shape::Plain("DoubleProperty") => Value::Double(0.0),
            Shape::Plain("UInt64Property") => Value::Unsigned(0),
            Shape::Plain("NameProperty") if self.keep => Value::Name(self.worded("None".to_string())?),
            Shape::Plain("StrProperty" | "TextProperty" | "Utf8StrProperty" | "AnsiStrProperty" | "VerseStringProperty") => Value::Text(String::new()),
            Shape::Plain("SoftObjectProperty" | "SoftClassProperty") => Value::Soft(String::new()),
            Shape::Plain(name) if object(name) => Value::Object(None),
            Shape::Plain(name) if name.starts_with("Int") || name.starts_with("UInt") || name == "ByteProperty" => Value::Int(0),
            Shape::Enum(_, name) => self.enumerated(kind, name, 0)?,
            Shape::Array(_) | Shape::Set(_) => Value::Array(Vec::new()),
            Shape::Map(..) => Value::Map(Vec::new()),
            Shape::Optional(_) => Value::Optional(None),
            Shape::Struct(_) | Shape::Plain(_) => self.unread(kind)?,
        })
    }

    fn enumerated(&mut self, kind: Kind, name: &str, value: i64) -> Result<Value, Refused> {
        Ok(match kind.enumerated(value) {
            Some(_) if !self.keep => Value::Bool(false),
            Some(member) if member.contains("::") => Value::Name(self.worded(member.to_string())?),
            Some(member) => Value::Name(self.worded([name, "::", member].concat())?),
            None => Value::Int(value),
        })
    }

    pub(crate) fn read(&mut self, c: &mut Cursor, kind: Kind, depth: usize) -> Result<Value, Refused> {
        if depth > DEEPEST {
            return Err(Refused::Layout("a value, one too deep in another"));
        }
        match kind.shape() {
            Shape::Plain(name) => self.plain(c, name),
            // One of a tagged package is a byte where its tag has nothing to name it in.
            Shape::Enum(None, _) if c.left() == 1 => self.plain(c, "ByteProperty"),
            Shape::Enum(..) => self.plain(c, "NameProperty"),
            Shape::Struct(_) => self.structure(c, kind, depth),
            Shape::Optional(of) => {
                let value = if c.bool()? { Some(Box::new(self.read(c, of, depth + 1)?)) } else { None };
                self.took(if self.keep { size_of::<Value>() } else { 0 })?;
                Ok(self.kept(|| Value::Optional(value)))
            }
            Shape::Array(of) => self.array(c, of, depth),
            Shape::Set(of) => {
                for _ in 0..c.count()? {
                    self.read(c, of, depth + 1)?;
                }
                self.elements(c, of, depth)
            }
            Shape::Map(key, value) => {
                for _ in 0..c.count()? {
                    self.read(c, key, depth + 1)?;
                }
                let mut pairs = Vec::new();
                for _ in 0..c.count()? {
                    let pair = (self.read(c, key, depth + 1)?, self.read(c, value, depth + 1)?);
                    self.add(&mut pairs, pair)?;
                }
                Ok(self.kept(|| Value::Map(pairs)))
            }
        }
    }

    fn array(&mut self, c: &mut Cursor, of: Kind, depth: usize) -> Result<Value, Refused> {
        let (count, tagged) = (c.clone().count()?, !self.package.unversioned);
        match of.shape() {
            Shape::Plain("ByteProperty") if !tagged || count > 0 && c.left() - 4 == count => {
                c.skip(4)?;
                let bytes = c.take(count)?;
                self.took(if self.keep { count } else { 0 })?;
                Ok(self.kept(|| Value::Bytes(bytes.to_vec())))
            }
            // Its elements are an enumeration's, which its tag does not say.
            Shape::Plain("ByteProperty") => {
                c.skip(4)?;
                let mut names = Vec::new();
                for _ in 0..count {
                    let name = self.plain(c, "NameProperty")?;
                    self.add(&mut names, name)?;
                }
                Ok(self.kept(|| Value::Array(names)))
            }
            // What struct they are is said once, in a tag of its own before the first.
            Shape::Struct(None) if tagged => {
                c.skip(4)?;
                let (package, mut nodes) = (self.package, Nodes::default());
                package.name(c)?;
                let size = head(c, package, &mut nodes)?.size;
                if size != c.left() {
                    return Err(Refused::Layout("an array's size"));
                }
                self.listed(c, count, Kind::Named(package, &nodes), depth)
            }
            _ => self.elements(c, of, depth),
        }
    }

    fn elements(&mut self, c: &mut Cursor, of: Kind, depth: usize) -> Result<Value, Refused> {
        let count = c.count()?;
        self.listed(c, count, of, depth)
    }

    fn listed(&mut self, c: &mut Cursor, count: usize, of: Kind, depth: usize) -> Result<Value, Refused> {
        let mut elements = Vec::new();
        for _ in 0..count {
            let element = self.read(c, of, depth + 1)?;
            self.add(&mut elements, element)?;
        }
        Ok(self.kept(|| Value::Array(elements)))
    }

    fn structure(&mut self, c: &mut Cursor, kind: Kind, depth: usize) -> Result<Value, Refused> {
        match kind.native() {
            Some(Native::Soft) => return self.soft(c),
            Some(native) => {
                native.pass(c, self.package.engine)?;
                return self.unread(kind);
            }
            None => {}
        }
        if self.package.unversioned && kind.schema().is_none() {
            return Err(Refused::Layout("a struct the mappings do not hold"));
        }
        let fields = self.fields(c, Of { schema: kind.schema(), object: false }, depth + 1)?;
        Ok(self.kept(|| Value::Struct(fields)))
    }

    fn soft(&mut self, c: &mut Cursor) -> Result<Value, Refused> {
        let package = self.package;
        if package.guessed && package.engine < PATHS_IN_TWO {
            return Err(Refused::Layout("a path 5.0 and 5.1 write otherwise"));
        }
        let mut path = self.named(c)?;
        if package.engine >= PATHS_IN_TWO {
            let object = package.name(c)?;
            if self.keep && !package.is(object, "None") {
                path = [&path, ".", &self.spelled(object)?].concat();
            }
        }
        // The path of an object inside that one.
        if package.engine >= PATHS_IN_UTF8 {
            let count = c.count()?;
            c.skip(count)?;
        } else {
            c.fstring()?;
        }
        Ok(self.kept(|| Value::Soft(path)))
    }

    fn named(&mut self, c: &mut Cursor) -> Result<String, Refused> {
        let name = self.package.name(c)?;
        if self.keep { self.spelled(name) } else { Ok(String::new()) }
    }

    fn text(&mut self, text: &str) -> Result<Value, Refused> {
        if self.keep { Ok(Value::Text(self.worded(text.to_string())?)) } else { Ok(Value::Bool(false)) }
    }

    fn plain(&mut self, c: &mut Cursor, kind: &str) -> Result<Value, Refused> {
        Ok(match kind {
            "BoolProperty" => Value::Bool(c.u8()? != 0),
            "ByteProperty" => Value::Int(i64::from(c.u8()?)),
            "IntProperty" => Value::Int(i64::from(c.i32()?)),
            "Int8Property" => Value::Int(i64::from(c.u8()? as i8)),
            "Int16Property" => Value::Int(i64::from(c.i16()?)),
            "UInt16Property" => Value::Int(i64::from(c.u16()?)),
            "UInt32Property" => Value::Int(i64::from(c.u32()?)),
            "Int64Property" => Value::Int(c.i64()?),
            "UInt64Property" => Value::Unsigned(c.u64()?),
            "FloatProperty" => Value::Float(c.f32()?),
            "DoubleProperty" => Value::Double(f64::from_bits(c.u64()?)),
            "NameProperty" => {
                let name = self.named(c)?;
                self.kept(|| Value::Name(name))
            }
            "StrProperty" => {
                let text = c.fstring()?;
                self.text(&text)?
            }
            "Utf8StrProperty" | "AnsiStrProperty" | "VerseStringProperty" => {
                let count = c.count()?;
                let text = String::from_utf8_lossy(c.take(count)?);
                self.text(&text)?
            }
            "TextProperty" => match text(c, self.package.engine)? {
                Some(source) => self.text(&source)?,
                None => self.passed(c, 0, kind)?,
            },
            "SoftObjectProperty" | "SoftClassProperty" => self.soft(c)?,
            "LazyObjectProperty" => self.passed(c, 16, kind)?,
            "DelegateProperty" | "VerseFunctionProperty" => self.passed(c, 4 + 8, kind)?,
            "MulticastDelegateProperty" | "MulticastInlineDelegateProperty" | "MulticastSparseDelegateProperty" => {
                let count = c.count()?;
                self.passed(c, count.checked_mul(4 + 8).ok_or(Refused::Short)?, kind)?
            }
            "FieldPathProperty" => {
                let count = c.count()?;
                self.passed(c, count.checked_mul(8).and_then(|names| names.checked_add(4)).ok_or(Refused::Short)?, kind)?
            }
            _ if object(kind) => {
                let index = c.i32()?;
                if !self.keep {
                    return Ok(Value::Bool(false));
                }
                let held = self.package.reference(index);
                if let Some(Reference::Imported { class, package, name }) = &held {
                    self.took(class.as_ref().map_or(0, String::len) + package.len() + name.len() + 3 * KEPT)?;
                }
                Value::Object(held)
            }
            _ => return Err(Refused::Layout("a property of a kind not read")),
        })
    }

    fn passed(&mut self, c: &mut Cursor, bytes: usize, kind: &str) -> Result<Value, Refused> {
        c.skip(bytes)?;
        if self.keep { Ok(Value::Unread(self.worded(kind.to_string())?)) } else { Ok(Value::Bool(false)) }
    }
}

// Whether structs that read as holding nothing may be written their own way instead, as the name that ends a struct's
// properties may be numbers too: where a tag says so, and in an Unreal 4 map or set, whose tag says no struct's name.
fn untold(kind: Kind, value: &Value, native: bool) -> bool {
    let empty = |held: &mut dyn Iterator<Item = &Value>| {
        let mut held = held.peekable();
        held.peek().is_some() && held.all(|value| matches!(value, Value::Struct(fields) if fields.is_empty()))
    };
    let unnamed = |kind: Kind| native || matches!(kind.shape(), Shape::Struct(None));
    match (kind.shape(), value) {
        (Shape::Struct(_), Value::Struct(fields)) => native && fields.is_empty(),
        (Shape::Array(_), Value::Array(held)) => native && empty(&mut held.iter()),
        (Shape::Set(of), Value::Array(held)) => unnamed(of) && empty(&mut held.iter()),
        (Shape::Map(key, of), Value::Map(held)) => unnamed(key) && empty(&mut held.iter().map(|pair| &pair.0)) || unnamed(of) && empty(&mut held.iter().map(|pair| &pair.1)),
        _ => false,
    }
}

fn object(kind: &str) -> bool {
    matches!(kind, "ObjectProperty" | "ClassProperty" | "WeakObjectProperty" | "InterfaceProperty" | "VerseDynamicProperty" | "VerseClassProperty")
}
