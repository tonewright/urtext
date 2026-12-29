// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::native::{native, Native};
use crate::stated::{each, element_tag, Held, Marks, Of, Stated};
use crate::text::text;
use crate::typed::{Kind, Nodes, Shape};
use crate::header::Header;
use crate::numbers::Numbers;
use crate::reference::{Name, Reference};
use std::borrow::Cow;
use urtext_cursor::{Cursor, Refused};
use urtext_fields::{Guid, Fields};

// Deeper than any object nests values, and shallow enough for a small thread's stack.
const DEEPEST: usize = 64;
// Bounds on the memory that an object is read into: a byte may state seven properties of zero, and a reference of four
// bytes may name a thousand characters. Each byte of the object allows `MOST_A_BYTE`, up to `MOST`. A long object may
// pass `MOST`, by `MOST_A_BYTE_OF_LONG` for each byte. Even the smallest object may
// take `LEAST`.
const MOST_A_BYTE: usize = 2048;
const MOST: usize = 256 << 20;
const MOST_A_BYTE_OF_LONG: usize = 64;
const LEAST: usize = 1 << 20;
// The most elements that room is made for at first.
const SOME: usize = 64;
// What an allocation costs beyond the text in it.
const KEPT: usize = 16;
// The slots of the cache of struct types.
const SEEN: usize = 16;
const PATHS_IN_TWO: i32 = 1007;
const PATHS_IN_UTF8: i32 = 1018;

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

/// The value of a property.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Value<'p> {
    /// A boolean.
    Bool(bool),
    /// An integer of any size, except an unsigned one of eight bytes. A time (`DateTime`, `Timespan`) is one too, in
    /// units of 100 nanoseconds, and so is an enumeration's value that the game's mappings do not name.
    Int(i64),
    /// An unsigned integer of eight bytes.
    Unsigned(u64),
    /// A float of four bytes.
    Float(f32),
    /// A float of eight bytes.
    Double(f64),
    /// A name, or the name of an enumeration's value (`EBlendMode::BLEND_Masked`).
    Name(Cow<'p, str>),
    /// A string, or a text as its author wrote it, before any translation. For a formatted text it is the pattern.
    Text(Cow<'p, str>),
    /// A reference to an object. `None` if it is null or names an object the package does not hold.
    Object(Option<Reference<'p>>),
    /// The path of an asset named without being imported (`/Game/…/SK_Hat.SK_Hat`). Empty or `None` if it names none.
    Soft(Cow<'p, str>),
    /// A struct of a few numbers, such as a vector, a rotation or a colour.
    Numbers(Numbers),
    /// A GUID.
    Guid(Guid),
    /// The properties that a struct states. Empty for a struct that is all zeros in a package without property names.
    Struct(Vec<Property<'p>>),
    /// The elements of an array or a set.
    Array(Vec<Value<'p>>),
    /// The elements of an array of bytes. An empty array of bytes may be a [`Value::Array`] instead.
    Bytes(&'p [u8]),
    /// The keys of a map, each with its value.
    Map(Vec<(Value<'p>, Value<'p>)>),
    /// An optional value.
    Optional(Option<Box<Value<'p>>>),
    /// A value that this reader does not read, by the name of its type (`DelegateProperty`, `NiagaraVariable`).
    Unread(Cow<'p, str>),
}

pub(crate) struct Walk<'p, 'a> {
    package: &'p Header<'a>,
    keep: bool,
    left: usize,
    // A stack: the properties of each struct being read follow those of the struct it lies in.
    stated: Vec<Property<'p>>,
    // A cache of how the structs seen last are written, indexed by the address of the struct's name.
    natives: [(&'p str, Option<Native>); SEEN],
}

impl<'p, 'a> Walk<'p, 'a> {
    pub(crate) fn new(package: &'p Header<'a>, len: usize) -> Self {
        Walk { package, keep: true, stated: Vec::new(), natives: [("", None); SEEN], left: len.saturating_mul(MOST_A_BYTE).saturating_add(LEAST).min(MOST.max(len.saturating_mul(MOST_A_BYTE_OF_LONG))) }
    }

    // Passes over values without building them.
    pub(crate) fn passing(package: &'p Header<'a>) -> Self {
        Walk { package, keep: false, stated: Vec::new(), natives: [("", None); SEEN], left: MOST }
    }

    fn took(&mut self, bytes: usize) -> Result<(), Refused> {
        self.left = self.left.checked_sub(bytes).ok_or(Refused::Malformed("the size of an object once read"))?;
        Ok(())
    }

    fn kept(&self, value: impl FnOnce() -> Value<'p>) -> Value<'p> {
        if self.keep { value() } else { Value::Bool(false) }
    }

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

    pub(crate) fn fields(&mut self, c: &mut Cursor<'p>, of: Of<'p>, depth: usize) -> Result<Vec<Property<'p>>, Refused> {
        let start = self.stated.len();
        let read = each(c, self.package, of, &mut |c, stated| {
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
        // The caller may go on past a refused struct, so none of its properties may stay on the stack.
        if let Err(why) = read.and_then(|()| self.took((self.stated.len() - start) * size_of::<Property>())) {
            self.stated.truncate(start);
            return Err(why);
        }
        Ok(self.stated.drain(start..).collect())
    }

    fn held(&mut self, c: &mut Cursor<'p>, stated: &Stated<'_, 'p, 'p>, depth: usize) -> Result<Value<'p>, Refused> {
        match stated.held {
            Held::Zero => self.zero(stated.kind),
            Held::Next => self.next(c, stated.kind, depth),
            Held::Whole(_, Marks { truth, .. }) if matches!(stated.kind.shape(), Shape::Plain("BoolProperty")) => Ok(Value::Bool(truth)),
            Held::Whole(bytes, marks) => self.whole(bytes, stated.kind, marks, depth),
        }
    }

    // Reads the value that a tag says `bytes` hold. As the tag says where it ends, the next one still reads if it does not.
    pub(crate) fn whole(&mut self, bytes: &'p [u8], kind: Kind<'_, 'p>, marks: Marks, depth: usize) -> Result<Value<'p>, Refused> {
        let mut own = Cursor::new(bytes);
        match self.read(&mut own, kind, depth) {
            Ok(value) if own.left() == 0 && !untold(kind, &value, marks.native) => Ok(value),
            _ => self.unread(kind),
        }
    }

    // Reads a property's value without a tag: an enumeration is written as a number here, and elsewhere as a name.
    pub(crate) fn next(&mut self, c: &mut Cursor<'p>, kind: Kind<'_, 'p>, depth: usize) -> Result<Value<'p>, Refused> {
        match kind.shape() {
            Shape::Enum(Some(under), name) => match self.read(c, under, depth + 1)? {
                Value::Int(value) => self.enumerated(kind, name, value),
                // An enumeration of eight bytes is unsigned, but the mappings hold signed numbers.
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

    pub(crate) fn read(&mut self, c: &mut Cursor<'p>, kind: Kind<'_, 'p>, depth: usize) -> Result<Value<'p>, Refused> {
        if depth > DEEPEST {
            return Err(Refused::Malformed("the nesting of a value"));
        }
        match kind.shape() {
            Shape::Plain(name) => self.plain(c, name),
            // With a tag, an enumeration whose value is one byte is written as a number.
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

    fn array(&mut self, c: &mut Cursor<'p>, of: Kind<'_, 'p>, depth: usize) -> Result<Value<'p>, Refused> {
        let (count, tagged) = (c.clone().count()?, !self.package.unversioned);
        match of.shape() {
            Shape::Plain("ByteProperty") if !tagged || count > 0 && c.left() - 4 == count => {
                c.skip(4)?;
                c.take(count).map(Value::Bytes)
            }
            // The elements are an enumeration's, written as names, which the tag does not say.
            Shape::Plain("ByteProperty") => {
                c.skip(4)?;
                let mut names = Vec::new();
                for _ in 0..count {
                    let name = self.plain(c, "NameProperty")?;
                    self.add(&mut names, name, count)?;
                }
                Ok(self.kept(|| Value::Array(names)))
            }
            Shape::Struct(None) if tagged => {
                c.skip(4)?;
                let (package, mut nodes) = (self.package, Nodes::default());
                element_tag(c, package, &mut nodes)?;
                self.listed(c, count, Kind::Named(package, &nodes), depth)
            }
            _ => self.elements(c, of, depth),
        }
    }

    fn elements(&mut self, c: &mut Cursor<'p>, of: Kind<'_, 'p>, depth: usize) -> Result<Value<'p>, Refused> {
        let count = c.count()?;
        self.listed(c, count, of, depth)
    }

    fn listed(&mut self, c: &mut Cursor<'p>, count: usize, of: Kind<'_, 'p>, depth: usize) -> Result<Value<'p>, Refused> {
        let mut elements = Vec::new();
        for _ in 0..count {
            let element = self.read(c, of, depth + 1)?;
            self.add(&mut elements, element, count)?;
        }
        Ok(self.kept(|| Value::Array(elements)))
    }

    // `None` for an author's own struct, whose name has a number (`Color_1`): it is not the engine's `Color`.
    fn native(&mut self, kind: Kind<'_, 'p>) -> Option<Native> {
        let Shape::Struct(Some(name)) = kind.shape() else { return None };
        if kind.numbered() {
            return None;
        }
        // A name lies at one address, which identifies it, and most structs are of the few types seen last.
        // Names lie some bytes apart, so the low bits of an address tell little.
        let seen = &mut self.natives[name.as_ptr() as usize / 8 % SEEN];
        if !std::ptr::eq(seen.0, name) {
            *seen = (name, native(name));
        }
        seen.1
    }

    fn structure(&mut self, c: &mut Cursor<'p>, kind: Kind<'_, 'p>, depth: usize) -> Result<Value<'p>, Refused> {
        match self.native(kind) {
            Some(Native::Soft) => return self.soft(c),
            Some(Native::Few(width, names)) => return Numbers::read(c, names, width, self.package.versions.five()).map(Value::Numbers),
            Some(Native::Named) => return c.guid().map(Value::Guid),
            Some(Native::Ticks) => return c.i64().map(Value::Int),
            Some(native) => {
                let passed = native.pass(c, self.package.versions);
                // With a tag this error is not reported: the struct is left unread.
                passed.map_err(|why| if self.package.unversioned && matches!(why, Refused::Unsupported(_)) { Refused::Unsupported(format!("the struct {}", kind.called()).into()) } else { why })?;
                return self.unread(kind);
            }
            None => {}
        }
        let fields = self.fields(c, Of::kind(kind), depth + 1)?;
        Ok(self.kept(|| Value::Struct(fields)))
    }

    pub(crate) fn soft(&mut self, c: &mut Cursor<'p>) -> Result<Value<'p>, Refused> {
        let package = self.package;
        if package.paths_listed {
            return Err(Refused::unsupported("a path stored in its package's header"));
        }
        let in_two = package.versions.since(PATHS_IN_TWO)?;
        let mut path = self.named(c)?;
        if in_two {
            let object = package.name(c)?;
            if self.keep && !package.is(object, "None") {
                path = self.worded([&path, ".", &package.spelled(object)].concat().into())?;
            }
        }
        // The path of an object inside that one. If the version is uncertain, the older form is read. Both forms take
        // as many bytes, except for UTF-16 text, which only the older one has.
        if package.versions.since(PATHS_IN_UTF8) == Ok(true) {
            c.list(1)?;
        } else {
            c.fstring()?;
        }
        Ok(self.kept(|| Value::Soft(path)))
    }

    fn named(&mut self, c: &mut Cursor<'p>) -> Result<Cow<'p, str>, Refused> {
        let name = self.package.name(c)?;
        if self.keep { self.spelled(name) } else { Ok("".into()) }
    }

    fn text(&mut self, text: Cow<'p, str>) -> Result<Value<'p>, Refused> {
        if self.keep { Ok(Value::Text(self.worded(text)?)) } else { Ok(Value::Bool(false)) }
    }

    fn plain(&mut self, c: &mut Cursor<'p>, kind: &'p str) -> Result<Value<'p>, Refused> {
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
                self.text(text)?
            }
            "Utf8StrProperty" | "AnsiStrProperty" | "VerseStringProperty" => {
                let text = String::from_utf8_lossy(c.elements(1)?.1);
                self.text(text)?
            }
            "TextProperty" => match text(c, self.package.versions)? {
                Some(source) => self.text(source)?,
                None => self.passed(c, 0, kind)?,
            },
            "SoftObjectProperty" | "SoftClassProperty" => self.soft(c)?,
            "LazyObjectProperty" => self.passed(c, 16, kind)?,
            "DelegateProperty" | "VerseFunctionProperty" => self.passed(c, 4 + 8, kind)?,
            "MulticastDelegateProperty" | "MulticastInlineDelegateProperty" | "MulticastSparseDelegateProperty" => {
                c.list(4 + 8)?;
                self.passed(c, 0, kind)?
            }
            "FieldPathProperty" => {
                c.list(8)?;
                self.passed(c, 4, kind)?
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
            _ => return Err(Refused::unsupported("a property of an unknown type")),
        })
    }

    fn passed(&mut self, c: &mut Cursor<'p>, bytes: usize, kind: &'p str) -> Result<Value<'p>, Refused> {
        c.skip(bytes)?;
        Ok(Value::Unread(kind.into()))
    }
}

// Whether structs that read as empty may have their own serializer: the name that ends properties may be numbers. A tag
// may say so. An Unreal 4 map's or set's tag names no struct, so there it is always possible.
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
