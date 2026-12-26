// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::stated::{each, head, Held, Of, Word};
use crate::typed::{Kind, Nodes, Shape};
use crate::value::Walk;
use crate::{Export, Package, Value};
use urtext_cursor::{Cursor, Refused};
use urtext_names::one_name;

/// A property an object states, its bytes found and not read.
pub(crate) struct Tag<'t, 'p> {
    name: Word<'p>,
    kind: Kind<'t, 'p>,
    flag: bool,
    // None where every byte of it is zero and none is written.
    value: Option<&'t [u8]>,
}

/// What `export` states its properties as.
pub(crate) fn of<'p>(package: &'p Package, export: &Export) -> Of<'p> {
    let schema = package.mappings.filter(|_| package.unversioned).and_then(|mappings| mappings.schema(package.class(export)?));
    Of { schema, object: true }
}

/// Passes over `export`'s properties and the mark that ends them, to what its class writes after them.
pub(crate) fn object(c: &mut Cursor, package: &Package, export: &Export) -> Result<(), Refused> {
    tagged(c, package, export, |_| Ok(()))
}

/// [`object`], giving `seen` each property.
pub(crate) fn tagged<'p>(c: &mut Cursor, package: &'p Package, export: &Export, seen: impl FnMut(Tag<'_, 'p>) -> Result<(), Refused>) -> Result<(), Refused> {
    stated(c, package, of(package, export), seen)?;
    if !export.is_default() && c.bool()? {
        c.skip(16)?;
    }
    Ok(())
}

pub(crate) fn stated<'p>(c: &mut Cursor, package: &'p Package, of: Of<'p>, mut seen: impl FnMut(Tag<'_, 'p>) -> Result<(), Refused>) -> Result<(), Refused> {
    let mut walk = Walk::passing(package);
    each(c, package, of, &mut |c, stated| {
        let (value, flag) = match stated.held {
            Held::Zero => (None, false),
            Held::Whole(bytes, marks) => (Some(bytes), marks.truth),
            Held::Next => {
                let from = c.at();
                walk.next(c, stated.kind, 0)?;
                let bytes = c.since(from);
                (Some(bytes), bytes.first().is_some_and(|&byte| byte != 0))
            }
        };
        seen(Tag { name: stated.name, kind: stated.kind, flag, value })
    })
}

impl<'p> Tag<'_, 'p> {
    pub(crate) fn is(&self, package: &Package, text: &str) -> bool {
        match self.name {
            Word::Stored(name) => package.is(name, text),
            Word::Told(name) => one_name(name, text),
        }
    }

    pub(crate) fn object(&self) -> Result<i32, Refused> {
        match (self.kind.shape(), self.value) {
            (Shape::Plain("ObjectProperty"), Some(value)) => Cursor::new(value).i32(),
            (Shape::Plain("ObjectProperty"), None) => Ok(0),
            _ => Err(Refused::Layout("an object property")),
        }
    }

    pub(crate) fn name(&self, package: &Package) -> Result<String, Refused> {
        match (self.kind.shape(), self.value) {
            (Shape::Plain("NameProperty"), Some(value)) => Ok(package.spelled(package.name(&mut Cursor::new(value))?).into_owned()),
            (Shape::Plain("NameProperty"), None) => Ok("None".to_string()),
            _ => Err(Refused::Layout("a name property")),
        }
    }

    /// It, read whole; none where every byte of it is zero.
    pub(crate) fn value(&self, package: &'p Package) -> Result<Option<Value<'p>>, Refused> {
        let Some(value) = self.value else { return Ok(None) };
        Walk::new(package, value.len()).read(&mut Cursor::new(value), self.kind, 0).map(Some)
    }

    pub(crate) fn boolean(&self) -> Result<bool, Refused> {
        match self.kind.shape() {
            Shape::Plain("BoolProperty") => Ok(self.flag),
            _ => Err(Refused::Layout("a boolean property")),
        }
    }

    pub(crate) fn fields(&self, package: &'p Package, seen: impl FnMut(Tag<'_, 'p>) -> Result<(), Refused>) -> Result<(), Refused> {
        match (self.kind.shape(), self.value) {
            (Shape::Struct(_), Some(value)) => stated(&mut Cursor::new(value), package, Of { schema: self.kind.schema(), object: false }, seen),
            (Shape::Struct(_), None) => Ok(()),
            _ => Err(Refused::Layout("a struct property")),
        }
    }

    pub(crate) fn objects(&self) -> Result<Vec<i32>, Refused> {
        let Shape::Array(of) = self.kind.shape() else { return Err(Refused::Layout("an array of objects")) };
        if !matches!(of.shape(), Shape::Plain("ObjectProperty")) {
            return Err(Refused::Layout("an array of objects"));
        }
        let mut c = Cursor::new(self.value.unwrap_or(&[0; 4]));
        let count = c.count()?;
        let objects = (0..count).map(|_| c.i32()).collect::<Result<Vec<i32>, Refused>>()?;
        if c.left() == 0 { Ok(objects) } else { Err(Refused::Layout("an array's elements")) }
    }

    /// Gives `seen` each element of an array of structs, as a property of that struct.
    pub(crate) fn elements(&self, package: &'p Package, mut seen: impl FnMut(Tag<'_, 'p>) -> Result<(), Refused>) -> Result<(), Refused> {
        let of = match self.kind.shape() {
            Shape::Array(of) if matches!(of.shape(), Shape::Struct(_)) => of,
            _ => return Err(Refused::Layout("an array of structs")),
        };
        let mut c = Cursor::new(self.value.unwrap_or(&[0; 4]));
        let (count, mut nodes) = (c.count()?, Nodes::default());
        // What struct they are is said once, in a tag of its own before the first.
        let kind = match of.shape() {
            Shape::Struct(None) if !package.unversioned => {
                package.name(&mut c)?;
                if head(&mut c, package, &mut nodes)?.size != c.left() {
                    return Err(Refused::Layout("an array's size"));
                }
                Kind::Named(package, &nodes)
            }
            _ => of,
        };
        let mut walk = Walk::passing(package);
        for _ in 0..count {
            let from = c.at();
            walk.read(&mut c, kind, 0)?;
            seen(Tag { name: self.name, kind, flag: false, value: Some(c.since(from)) })?;
        }
        if c.left() == 0 { Ok(()) } else { Err(Refused::Layout("an array's elements")) }
    }
}
