// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::stated::{each, element_tag, Held, Of, Word};
use crate::typed::{Kind, Nodes, Shape};
use crate::value::Walk;
use crate::{Export, Header, Value};
use urtext_cursor::{Cursor, Refused};
use urtext_fields::Fields;
use urtext_names::one_name;

// A stated property whose bytes are found but not read.
pub(crate) struct Tag<'t, 'p> {
    name: Word<'p>,
    kind: Kind<'t, 'p>,
    flag: bool,
    // `None` if the value is all zeros, and no bytes are written for it.
    value: Option<&'t [u8]>,
    // Whether the value has no tag of its own, so that an enumeration is a number.
    bare: bool,
}

pub(crate) fn of<'p>(package: &'p Header, export: &Export) -> Of<'p> {
    let named = package.class(export).unwrap_or_default();
    Of { schema: package.mappings.filter(|_| package.unversioned).and_then(|mappings| mappings.schema(named)), object: true, named }
}

// Passes over the properties and the object GUID that may follow them, to what the class writes itself.
pub(crate) fn object(c: &mut Cursor, package: &Header, export: &Export) -> Result<(), Refused> {
    tagged(c, package, export, |_| Ok(()))
}

pub(crate) fn tagged<'p>(c: &mut Cursor, package: &'p Header, export: &Export, seen: impl FnMut(Tag<'_, 'p>) -> Result<(), Refused>) -> Result<(), Refused> {
    stated(c, package, of(package, export), seen)?;
    if !export.is_default() && c.bool()? {
        c.skip(16)?;
    }
    Ok(())
}

pub(crate) fn stated<'p>(c: &mut Cursor, package: &'p Header, of: Of<'p>, mut seen: impl FnMut(Tag<'_, 'p>) -> Result<(), Refused>) -> Result<(), Refused> {
    let mut walk = Walk::passing(package);
    each(c, package, of, &mut |c, stated| {
        let (value, flag, bare) = match stated.held {
            Held::Zero => (None, false, true),
            Held::Whole(bytes, marks) => (Some(bytes), marks.truth, false),
            Held::Next => {
                let from = c.at();
                walk.next(c, stated.kind, 0)?;
                let bytes = c.since(from);
                (Some(bytes), bytes.first().is_some_and(|&byte| byte != 0), true)
            }
        };
        seen(Tag { name: stated.name, kind: stated.kind, flag, value, bare })
    })
}

impl<'p> Tag<'_, 'p> {
    pub(crate) fn is(&self, package: &Header, text: &str) -> bool {
        match self.name {
            Word::Stored(name) => package.is(name, text),
            Word::Told(name) => one_name(name, text),
        }
    }

    pub(crate) fn object(&self) -> Result<i32, Refused> {
        match (self.kind.shape(), self.value) {
            (Shape::Plain("ObjectProperty"), Some(value)) => Cursor::new(value).i32(),
            (Shape::Plain("ObjectProperty"), None) => Ok(0),
            _ => Err(Refused::Malformed("an object property")),
        }
    }

    pub(crate) fn name(&self, package: &Header) -> Result<String, Refused> {
        match (self.kind.shape(), self.value) {
            (Shape::Plain("NameProperty"), Some(value)) => Ok(package.spelled(package.name(&mut Cursor::new(value))?).into_owned()),
            (Shape::Plain("NameProperty"), None) => Ok("None".to_string()),
            _ => Err(Refused::Malformed("a name property")),
        }
    }

    pub(crate) fn value(&self, package: &'p Header) -> Result<Option<Value<'p>>, Refused> {
        let Some(value) = self.value else { return Ok(None) };
        let (mut walk, mut c) = (Walk::new(package, value.len()), Cursor::new(value));
        if self.bare { walk.next(&mut c, self.kind, 0) } else { walk.read(&mut c, self.kind, 0) }.map(Some)
    }

    pub(crate) fn boolean(&self) -> Result<bool, Refused> {
        match self.kind.shape() {
            Shape::Plain("BoolProperty") => Ok(self.flag),
            _ => Err(Refused::Malformed("a boolean property")),
        }
    }

    pub(crate) fn fields(&self, package: &'p Header, seen: impl FnMut(Tag<'_, 'p>) -> Result<(), Refused>) -> Result<(), Refused> {
        match (self.kind.shape(), self.value) {
            (Shape::Struct(_), Some(value)) => stated(&mut Cursor::new(value), package, Of::kind(self.kind), seen),
            (Shape::Struct(_), None) => Ok(()),
            _ => Err(Refused::Malformed("a struct property")),
        }
    }

    pub(crate) fn objects(&self) -> Result<Vec<i32>, Refused> {
        let Shape::Array(of) = self.kind.shape() else { return Err(Refused::Malformed("an array of objects")) };
        if !matches!(of.shape(), Shape::Plain("ObjectProperty")) {
            return Err(Refused::Malformed("an array of objects"));
        }
        let mut c = Cursor::new(self.value.unwrap_or(&[0; 4]));
        let count = c.count()?;
        let objects = (0..count).map(|_| c.i32()).collect::<Result<Vec<i32>, Refused>>()?;
        if c.left() == 0 { Ok(objects) } else { Err(Refused::Malformed("an array's elements")) }
    }

    pub(crate) fn elements(&self, package: &'p Header, mut seen: impl FnMut(Tag<'_, 'p>) -> Result<(), Refused>) -> Result<(), Refused> {
        let of = match self.kind.shape() {
            Shape::Array(of) if matches!(of.shape(), Shape::Struct(_)) => of,
            _ => return Err(Refused::Malformed("an array of structs")),
        };
        let mut c = Cursor::new(self.value.unwrap_or(&[0; 4]));
        let (count, mut nodes) = (c.count()?, Nodes::default());
        let kind = match of.shape() {
            Shape::Struct(None) if !package.unversioned => {
                element_tag(&mut c, package, &mut nodes)?;
                Kind::Named(package, &nodes)
            }
            _ => of,
        };
        let mut walk = Walk::passing(package);
        for _ in 0..count {
            let from = c.at();
            walk.read(&mut c, kind, 0)?;
            seen(Tag { name: self.name, kind, flag: false, value: Some(c.since(from)), bare: false })?;
        }
        if c.left() == 0 { Ok(()) } else { Err(Refused::Malformed("an array's elements")) }
    }
}
