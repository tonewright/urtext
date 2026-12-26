// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::native::{native, Native};
use crate::stated::{each, head, Held, Marks, Of, Stated};
use crate::text::text;
use crate::typed::{Kind, Nodes, Shape};
use crate::{Header, Name, Numbers, Property, Reference};
use std::borrow::Cow;
use urtext_cursor::{Cursor, Guid, Refused};

// Deeper than any object's, and shallow enough for a small thread's stack.
const DEEPEST: usize = 64;
// What a value is read into is held to a bound, as a byte may state seven properties of zero, and a reference of four bytes
// name a thousand characters: to so much for each byte of its object, and to a quarter of a gigabyte but for an object that
// long that it could not fit.
const MOST_A_BYTE: usize = 2048;
const MOST: usize = 256 << 20;
const MOST_A_BYTE_OF_LONG: usize = 64;
const LEAST: usize = 1 << 20;
// How many of a list's elements room is made for at first, at most.
const SOME: usize = 64;
// What the system adds to each text it keeps.
const KEPT: usize = 16;
const PATHS_IN_TWO: i32 = 1007;
const PATHS_IN_UTF8: i32 = 1018;

/// A property's value, as its tag or its game's mappings say to read it.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Value<'p> {
    /// A boolean.
    Bool(bool),
    /// An integer of any width, but an unsigned one of eight bytes; and a time (`DateTime`, `Timespan`), in ten-millionths of a
    /// second.
    Int(i64),
    /// An unsigned integer of eight bytes.
    Unsigned(u64),
    /// A float.
    Float(f32),
    /// A float of eight bytes.
    Double(f64),
    /// A name, or an enumeration's value by its name (`EBlendMode::BLEND_Masked`).
    Name(Cow<'p, str>),
    /// A string, or a text as its author wrote it before any translation, or the pattern it is made by.
    Text(Cow<'p, str>),
    /// An object, none for null or one the package does not hold.
    Object(Option<Reference<'p>>),
    /// An asset named without importing it, by the object's path (`/Game/…/SK_Hat.SK_Hat`).
    Soft(Cow<'p, str>),
    /// A struct of a few numbers: a vector, a rotation, a colour.
    Numbers(Numbers),
    /// A GUID.
    Guid(Guid),
    /// A struct's own properties; none where a package that keeps no property's name says that all of it is zero.
    Struct(Vec<Property<'p>>),
    /// An array's or a set's elements.
    Array(Vec<Value<'p>>),
    /// An array's elements where each is a byte.
    Bytes(Vec<u8>),
    /// A map's keys, each with its value.
    Map(Vec<(Value<'p>, Value<'p>)>),
    /// What may be there or not.
    Optional(Option<Box<Value<'p>>>),
    /// A value of a kind this reader does not read, by its kind (`DelegateProperty`, `NiagaraVariable`).
    Unread(Cow<'p, str>),
}

/// Reads values, or passes over them, and holds what they take to a bound.
pub(crate) struct Walk<'p, 'a> {
    pub(crate) package: &'p Header<'a>,
    keep: bool,
    left: usize,
    // The properties of the structs being read, each struct's after those of the one it lies in.
    stated: Vec<Property<'p>>,
    // How the structs seen last are written, each in the place its name's gives it.
    natives: [(&'p str, Option<Native>); 16],
}

impl<'p, 'a> Walk<'p, 'a> {
    pub(crate) fn new(package: &'p Header<'a>, len: usize) -> Self {
        Walk { package, keep: true, stated: Vec::new(), natives: [("", None); 16], left: len.saturating_mul(MOST_A_BYTE).saturating_add(LEAST).min(MOST.max(len.saturating_mul(MOST_A_BYTE_OF_LONG))) }
    }

    /// What passes over values and makes none.
    pub(crate) fn passing(package: &'p Header<'a>) -> Self {
        Walk { package, keep: false, stated: Vec::new(), natives: [("", None); 16], left: MOST }
    }

    fn took(&mut self, bytes: usize) -> Result<(), Refused> {
        self.left = self.left.checked_sub(bytes).ok_or(Refused::Layout("what an object is read into"))?;
        Ok(())
    }

    fn kept(&self, value: impl FnOnce() -> Value<'p>) -> Value<'p> {
        if self.keep { value() } else { Value::Bool(false) }
    }

    // `value` at the end of `held`, one of about `count`, the room it is given counted.
    fn add<T>(&mut self, held: &mut Vec<T>, value: T, count: usize) -> Result<(), Refused> {
        if !self.keep {
            return Ok(());
        }
        if held.len() == held.capacity() {
            let more = if held.is_empty() { count.clamp(1, SOME) } else { held.len() };
            self.took(more * size_of::<T>())?;
            held.reserve_exact(more);
        }
        held.push(value);
        Ok(())
    }

    fn worded(&mut self, text: Cow<'p, str>) -> Result<Cow<'p, str>, Refused> {
        self.took(if let Cow::Owned(text) = &text { text.len() + KEPT } else { 0 })?;
        Ok(text)
    }

    fn unread(&mut self, kind: Kind<'_, 'p>) -> Result<Value<'p>, Refused> {
        if self.keep { Ok(Value::Unread(self.worded(kind.called())?)) } else { Ok(Value::Bool(false)) }
    }

    pub(crate) fn spelled(&mut self, name: Name) -> Result<Cow<'p, str>, Refused> {
        let text = self.package.spelled(name);
        self.worded(text)
    }

    pub(crate) fn fields(&mut self, c: &mut Cursor, of: Of<'p>, depth: usize) -> Result<Vec<Property<'p>>, Refused> {
        let start = self.stated.len();
        let read = each(c, self.package, of, &mut |c, stated| {
            // Its tag has said where it ends.
            if !self.keep && matches!(stated.held, Held::Whole(..)) {
                return Ok(());
            }
            let value = self.held(c, &stated, depth)?;
            if self.keep {
                let name = self.worded(stated.name.spelled(self.package))?;
                if self.stated.len() == self.stated.capacity() {
                    let more = self.stated.len().max(SOME);
                    self.took(more * size_of::<Property>())?;
                    self.stated.reserve_exact(more);
                }
                self.stated.push(Property { name, stored: stated.name.stored(), index: stated.index, value });
            }
            Ok(())
        });
        // One struct refused is passed over where its tag says how long it is, and leaves none of its own.
        if let Err(why) = read.and_then(|()| self.took((self.stated.len() - start) * size_of::<Property>())) {
            self.stated.truncate(start);
            return Err(why);
        }
        Ok(self.stated.drain(start..).collect())
    }

    fn held(&mut self, c: &mut Cursor, stated: &Stated<'_, 'p, '_>, depth: usize) -> Result<Value<'p>, Refused> {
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
    pub(crate) fn next(&mut self, c: &mut Cursor, kind: Kind<'_, 'p>, depth: usize) -> Result<Value<'p>, Refused> {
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

    fn zero(&mut self, kind: Kind<'_, 'p>) -> Result<Value<'p>, Refused> {
        Ok(match kind.shape() {
            Shape::Plain("BoolProperty") => Value::Bool(false),
            Shape::Plain("FloatProperty") => Value::Float(0.0),
            Shape::Plain("DoubleProperty") => Value::Double(0.0),
            Shape::Plain("UInt64Property") => Value::Unsigned(0),
            Shape::Plain("NameProperty") => Value::Name("None".into()),
            Shape::Plain("StrProperty" | "TextProperty" | "Utf8StrProperty" | "AnsiStrProperty" | "VerseStringProperty") => Value::Text("".into()),
            Shape::Plain("SoftObjectProperty" | "SoftClassProperty") => Value::Soft("".into()),
            Shape::Plain(name) if object(name) => Value::Object(None),
            Shape::Plain(name) if name.starts_with("Int") || name.starts_with("UInt") || name == "ByteProperty" => Value::Int(0),
            Shape::Enum(_, name) => self.enumerated(kind, name, 0)?,
            Shape::Array(_) | Shape::Set(_) => Value::Array(Vec::new()),
            Shape::Map(..) => Value::Map(Vec::new()),
            Shape::Optional(_) => Value::Optional(None),
            Shape::Struct(_) => match self.native(kind) {
                Some(Native::Few(width, names)) => Value::Numbers(Numbers::zero(names, width, self.package.versions.five())),
                Some(Native::Named) => Value::Guid(Guid::default()),
                Some(Native::Ticks) => Value::Int(0),
                Some(Native::Soft) => Value::Soft("".into()),
                Some(_) => self.unread(kind)?,
                None => Value::Struct(Vec::new()),
            },
            Shape::Plain(_) => self.unread(kind)?,
        })
    }

    fn enumerated(&mut self, kind: Kind<'_, 'p>, name: &str, value: i64) -> Result<Value<'p>, Refused> {
        Ok(match kind.enumerated(value) {
            Some(_) if !self.keep => Value::Bool(false),
            Some(member) if member.contains("::") => Value::Name(member.into()),
            Some(member) => Value::Name(self.worded([name, "::", member].concat().into())?),
            None => Value::Int(value),
        })
    }

    pub(crate) fn read(&mut self, c: &mut Cursor, kind: Kind<'_, 'p>, depth: usize) -> Result<Value<'p>, Refused> {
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
                let count = c.count()?;
                for _ in 0..count {
                    let pair = (self.read(c, key, depth + 1)?, self.read(c, value, depth + 1)?);
                    self.add(&mut pairs, pair, count)?;
                }
                Ok(self.kept(|| Value::Map(pairs)))
            }
        }
    }

    fn array(&mut self, c: &mut Cursor, of: Kind<'_, 'p>, depth: usize) -> Result<Value<'p>, Refused> {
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
                    self.add(&mut names, name, count)?;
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

    fn elements(&mut self, c: &mut Cursor, of: Kind<'_, 'p>, depth: usize) -> Result<Value<'p>, Refused> {
        let count = c.count()?;
        self.listed(c, count, of, depth)
    }

    fn listed(&mut self, c: &mut Cursor, count: usize, of: Kind<'_, 'p>, depth: usize) -> Result<Value<'p>, Refused> {
        let mut elements = Vec::new();
        for _ in 0..count {
            let element = self.read(c, of, depth + 1)?;
            self.add(&mut elements, element, count)?;
        }
        Ok(self.kept(|| Value::Array(elements)))
    }

    // How the engine writes the struct `kind` is, where not by its properties: none for an author's own, numbered `Color_1`.
    fn native(&mut self, kind: Kind<'_, 'p>) -> Option<Native> {
        let Shape::Struct(Some(name)) = kind.shape() else { return None };
        if kind.numbered() {
            return None;
        }
        // A name lies in one place, and most structs are of the few seen just before.
        let seen = &mut self.natives[name.as_ptr() as usize / 8 % 16];
        if !std::ptr::eq(seen.0, name) {
            *seen = (name, native(name));
        }
        seen.1
    }

    fn structure(&mut self, c: &mut Cursor, kind: Kind<'_, 'p>, depth: usize) -> Result<Value<'p>, Refused> {
        match self.native(kind) {
            Some(Native::Soft) => return self.soft(c),
            Some(Native::Few(width, names)) => return Numbers::read(c, names, width, self.package.versions.five()).map(Value::Numbers),
            Some(Native::Named) => return c.guid().map(|guid| Value::Guid(Guid(guid))),
            Some(Native::Ticks) => return c.i64().map(Value::Int),
            Some(native) => {
                let passed = native.pass(c, self.package.versions);
                // A tag says where one ends, and none is refused for it.
                passed.map_err(|why| if self.package.unversioned && matches!(why, Refused::Unsupported(_)) { Refused::Unsupported(format!("the struct {}", kind.called()).into()) } else { why })?;
                return self.unread(kind);
            }
            None => {}
        }
        let fields = self.fields(c, Of::kind(kind), depth + 1)?;
        Ok(self.kept(|| Value::Struct(fields)))
    }

    pub(crate) fn soft(&mut self, c: &mut Cursor) -> Result<Value<'p>, Refused> {
        let package = self.package;
        if package.paths_listed {
            return Err(Refused::unsupported("a path its package lists in its header"));
        }
        let in_two = package.versions.since(PATHS_IN_TWO)?;
        let mut path = self.named(c)?;
        if in_two {
            let object = package.name(c)?;
            if self.keep && !package.is(object, "None") {
                path = self.worded([&path, ".", &package.spelled(object)].concat().into())?;
            }
        }
        // The path of an object inside that one.
        // As long either way, but where it is in UTF-16, which one that may be of both is taken for.
        if package.versions.since(PATHS_IN_UTF8) == Ok(true) {
            let count = c.count()?;
            c.skip(count)?;
        } else {
            c.fstring()?;
        }
        Ok(self.kept(|| Value::Soft(path)))
    }

    fn named(&mut self, c: &mut Cursor) -> Result<Cow<'p, str>, Refused> {
        let name = self.package.name(c)?;
        if self.keep { self.spelled(name) } else { Ok("".into()) }
    }

    fn text(&mut self, text: &str) -> Result<Value<'p>, Refused> {
        if self.keep { Ok(Value::Text(self.worded(text.to_string().into())?)) } else { Ok(Value::Bool(false)) }
    }

    fn plain(&mut self, c: &mut Cursor, kind: &'p str) -> Result<Value<'p>, Refused> {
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
            "TextProperty" => match text(c, self.package.versions)? {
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
                    let owned = [class.as_ref(), Some(package), Some(name)].into_iter().flatten().filter(|text| matches!(text, Cow::Owned(_)));
                    self.took(owned.map(|text| text.len() + KEPT).sum())?;
                }
                Value::Object(held)
            }
            _ => return Err(Refused::unsupported("a property of its kind")),
        })
    }

    fn passed(&mut self, c: &mut Cursor, bytes: usize, kind: &'p str) -> Result<Value<'p>, Refused> {
        c.skip(bytes)?;
        Ok(Value::Unread(kind.into()))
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
