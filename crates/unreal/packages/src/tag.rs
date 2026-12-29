// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::borrow::Cow;

use crate::header::Header;
use crate::reference::Reference;
use crate::stated::{each, element_tag, Held, Marks, Of, Word};
use crate::typed::{Kind, Nodes, Shape};
use crate::value::{Value, Walk};
use urtext_cursor::{Cursor, Refused};
use urtext_names::one_name;

/// A property whose bytes are found but not read, so that a reader reads only those it asks for by [name](Tag::is).
pub struct Tag<'t, 'p> {
    package: &'p Header<'p>,
    name: Word<'p>,
    kind: Kind<'t, 'p>,
    held: Bytes<'p>,
}

#[derive(Clone, Copy)]
enum Bytes<'p> {
    // The value is all zeros, and no bytes are written for it.
    Zero,
    // Without a tag of its own, so that an enumeration is a number.
    Bare(&'p [u8]),
    Tagged(&'p [u8], Marks),
}

impl std::fmt::Debug for Tag<'_, '_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Tag").field("name", &self.name.spelled(self.package)).finish_non_exhaustive()
    }
}

// Calls `seen` with each property that `of` states from `c` on.
pub(crate) fn stated<'p>(c: &mut Cursor<'p>, package: &'p Header<'p>, of: Of<'p>, mut seen: impl FnMut(Tag<'_, 'p>) -> Result<(), Refused>) -> Result<(), Refused> {
    let mut walk = Walk::passing(package);
    each(c, package, of, &mut |c, stated| {
        let held = match stated.held {
            Held::Zero => Bytes::Zero,
            Held::Whole(bytes, marks) => Bytes::Tagged(bytes, marks),
            Held::Next => {
                let from = c.at();
                walk.next(c, stated.kind, 0)?;
                Bytes::Bare(c.since(from))
            }
        };
        seen(Tag { package, name: stated.name, kind: stated.kind, held })
    })
}

impl<'p> Tag<'_, 'p> {
    /// Whether the property is named `text`, ignoring case.
    pub fn is(&self, text: &str) -> bool {
        match self.name {
            Word::Stored(name) => self.package.is(name, text),
            Word::Told(name) => one_name(name, text),
        }
    }

    // `None` if the value is all zeros, which has no bytes.
    fn bytes(&self) -> Option<&'p [u8]> {
        match self.held {
            Bytes::Zero => None,
            Bytes::Bare(bytes) | Bytes::Tagged(bytes, _) => Some(bytes),
        }
    }

    // What `read` makes of all the bytes of a value, or `zero` if it is all zeros.
    fn all<T>(&self, zero: T, refused: &'static str, read: impl FnOnce(&mut Cursor<'p>) -> Result<T, Refused>) -> Result<T, Refused> {
        let Some(bytes) = self.bytes() else { return Ok(zero) };
        let mut c = Cursor::new(bytes);
        let read = read(&mut c)?;
        if c.left() == 0 { Ok(read) } else { Err(Refused::Malformed(refused)) }
    }

    /// Returns the object that it refers to, or `None` if it refers to none. Fails if it is of another type.
    pub fn object(&self) -> Result<Option<Reference<'p>>, Refused> {
        const REFUSED: &str = "an object property";
        match self.kind.shape() {
            Shape::Plain("ObjectProperty") => Ok(self.package.reference(self.all(0, REFUSED, Cursor::i32)?)),
            _ => Err(Refused::Malformed(REFUSED)),
        }
    }

    /// Returns the name that it holds. Fails if it is of another type.
    pub fn name(&self) -> Result<Cow<'p, str>, Refused> {
        const REFUSED: &str = "a name property";
        match self.kind.shape() {
            Shape::Plain("NameProperty") => self.all("None".into(), REFUSED, |c| self.package.name(c).map(|name| self.package.spelled(name))),
            _ => Err(Refused::Malformed(REFUSED)),
        }
    }

    /// Returns the float of four bytes that it holds. Fails if it is of another type.
    pub fn float(&self) -> Result<f32, Refused> {
        const REFUSED: &str = "a float property";
        match self.kind.shape() {
            Shape::Plain("FloatProperty") => self.all(0.0, REFUSED, Cursor::f32),
            _ => Err(Refused::Malformed(REFUSED)),
        }
    }

    /// Returns the boolean that it holds. Fails if it is of another type.
    pub fn boolean(&self) -> Result<bool, Refused> {
        match (self.kind.shape(), self.held) {
            (Shape::Plain("BoolProperty"), Bytes::Zero) => Ok(false),
            (Shape::Plain("BoolProperty"), Bytes::Bare(bytes)) => Ok(bytes.first().is_some_and(|&byte| byte != 0)),
            (Shape::Plain("BoolProperty"), Bytes::Tagged(_, marks)) => Ok(marks.truth),
            _ => Err(Refused::Malformed("a boolean property")),
        }
    }

    /// Returns its value, or `None` if that is all zeros. Fails only if the package stores no property names, and otherwise is
    /// [`Value::Unread`] if the value does not read.
    pub fn value(&self) -> Result<Option<Value<'p>>, Refused> {
        match self.held {
            Bytes::Zero => Ok(None),
            Bytes::Bare(bytes) => Walk::new(self.package, bytes.len()).next(&mut Cursor::new(bytes), self.kind, 0).map(Some),
            Bytes::Tagged(_, marks) if matches!(self.kind.shape(), Shape::Plain("BoolProperty")) => Ok(Some(Value::Bool(marks.truth))),
            Bytes::Tagged(bytes, marks) => Walk::new(self.package, bytes.len()).whole(bytes, self.kind, marks, 0).map(Some),
        }
    }

    /// Calls `seen` with each property that it states as a struct. Fails if it is of another type.
    pub fn fields(&self, seen: impl FnMut(Tag<'_, 'p>) -> Result<(), Refused>) -> Result<(), Refused> {
        const REFUSED: &str = "a struct property";
        match self.kind.shape() {
            Shape::Struct(_) => self.all((), REFUSED, |c| stated(c, self.package, Of::kind(self.kind), seen)),
            _ => Err(Refused::Malformed(REFUSED)),
        }
    }

    /// Returns the objects that it refers to as an array, `None` for one that refers to nothing. Fails if it is of another type.
    pub fn objects(&self) -> Result<Vec<Option<Reference<'p>>>, Refused> {
        const REFUSED: &str = "an array of objects";
        match self.kind.shape() {
            Shape::Array(of) if matches!(of.shape(), Shape::Plain("ObjectProperty")) => self.all(Vec::new(), REFUSED, |c| {
                let count = c.count()?;
                (0..count).map(|_| Ok(self.package.reference(c.i32()?))).collect()
            }),
            _ => Err(Refused::Malformed(REFUSED)),
        }
    }

    /// Calls `seen` with each struct of an array. Each can be asked for its [fields](Tag::fields). Fails if it is of another
    /// type.
    pub fn elements(&self, mut seen: impl FnMut(Tag<'_, 'p>) -> Result<(), Refused>) -> Result<(), Refused> {
        const REFUSED: &str = "an array of structs";
        let of = match self.kind.shape() {
            Shape::Array(of) if matches!(of.shape(), Shape::Struct(_)) => of,
            _ => return Err(Refused::Malformed(REFUSED)),
        };
        let package = self.package;
        self.all((), REFUSED, |c| {
            let (count, mut nodes) = (c.count()?, Nodes::default());
            let kind = match of.shape() {
                Shape::Struct(None) if !package.unversioned => {
                    element_tag(c, package, &mut nodes)?;
                    Kind::Named(package, &nodes)
                }
                _ => of,
            };
            let mut walk = Walk::passing(package);
            for _ in 0..count {
                let from = c.at();
                walk.read(c, kind, 0)?;
                seen(Tag { package, name: self.name, kind, held: Bytes::Tagged(c.since(from), Marks::default()) })?;
            }
            Ok(())
        })
    }
}
