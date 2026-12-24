// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::{Export, Name, Package};
use urtext_cursor::{Cursor, Refused};

pub(crate) struct Tag<'a> {
    pub(crate) name: Name,
    pub(crate) kind: Name,
    pub(crate) inner: Option<Name>,
    pub(crate) flag: bool,
    pub(crate) value: &'a [u8],
}

pub(crate) fn object(c: &mut Cursor, package: &Package, export: &Export) -> Result<(), Refused> {
    tagged(c, package, export, |_| Ok(()))
}

pub(crate) fn tagged<'a>(c: &mut Cursor<'a>, package: &Package, export: &Export, seen: impl FnMut(Tag<'a>) -> Result<(), Refused>) -> Result<(), Refused> {
    each(c, package, seen)?;
    if !export.is_default() && c.bool()? {
        c.skip(16)?;
    }
    Ok(())
}

pub(crate) fn skip(c: &mut Cursor, package: &Package) -> Result<(), Refused> {
    each(c, package, |_| Ok(()))
}

pub(crate) fn each<'a>(c: &mut Cursor<'a>, package: &Package, mut seen: impl FnMut(Tag<'a>) -> Result<(), Refused>) -> Result<(), Refused> {
    if package.unversioned() {
        return Err(Refused::Unversioned);
    }
    loop {
        let name = package.name(c)?;
        if package.is(name, "None") {
            return Ok(());
        }
        let (kind, inner, flag, size) = head(c, package)?;
        let value = c.take(size)?;
        seen(Tag { name, kind, inner, flag, value })?;
    }
}

fn head(c: &mut Cursor, package: &Package) -> Result<(Name, Option<Name>, bool, usize), Refused> {
    let kind = package.name(c)?;
    let size = usize::try_from(c.i32()?).map_err(|_| Refused::Layout("a property's size"))?;
    c.skip(4)?;
    let mut flag = false;
    let inner = match package.text(kind) {
        "StructProperty" => {
            let inner = package.name(c)?;
            c.skip(16)?;
            Some(inner)
        }
        "ByteProperty" | "EnumProperty" | "ArrayProperty" | "SetProperty" => Some(package.name(c)?),
        "BoolProperty" => {
            flag = c.u8()? != 0;
            None
        }
        "MapProperty" => {
            c.skip(16)?;
            None
        }
        _ => None,
    };
    if c.u8()? != 0 {
        c.skip(16)?;
    }
    Ok((kind, inner, flag, size))
}

impl Tag<'_> {
    pub(crate) fn object(&self, package: &Package) -> Result<i32, Refused> {
        match package.is(self.kind, "ObjectProperty") {
            true => Cursor::new(self.value).i32(),
            false => Err(Refused::Layout("an object property")),
        }
    }

    pub(crate) fn name(&self, package: &Package) -> Result<Name, Refused> {
        match package.is(self.kind, "NameProperty") {
            true => package.name(&mut Cursor::new(self.value)),
            false => Err(Refused::Layout("a name property")),
        }
    }

    pub(crate) fn boolean(&self, package: &Package) -> Result<bool, Refused> {
        match package.is(self.kind, "BoolProperty") {
            true => Ok(self.flag),
            false => Err(Refused::Layout("a boolean property")),
        }
    }

    pub(crate) fn fields(&self, package: &Package, seen: impl FnMut(Tag<'_>) -> Result<(), Refused>) -> Result<(), Refused> {
        match package.is(self.kind, "StructProperty") {
            true => each(&mut Cursor::new(self.value), package, seen),
            false => Err(Refused::Layout("a struct property")),
        }
    }

    pub(crate) fn objects(&self, package: &Package) -> Result<Vec<i32>, Refused> {
        if !package.is(self.kind, "ArrayProperty") || !self.inner.is_some_and(|inner| package.is(inner, "ObjectProperty")) {
            return Err(Refused::Layout("an array of objects"));
        }
        let mut c = Cursor::new(self.value);
        let count = c.count()?;
        let objects = (0..count).map(|_| c.i32()).collect::<Result<Vec<i32>, Refused>>()?;
        match c.at() == self.value.len() {
            true => Ok(objects),
            false => Err(Refused::Layout("an array's elements")),
        }
    }

    pub(crate) fn tagged_elements(&self, package: &Package, mut seen: impl FnMut(Tag<'_>) -> Result<(), Refused>) -> Result<(), Refused> {
        if !package.is(self.kind, "ArrayProperty") || !self.inner.is_some_and(|inner| package.is(inner, "StructProperty")) {
            return Err(Refused::Layout("an array of structs"));
        }
        let mut c = Cursor::new(self.value);
        let count = c.count()?;
        let name = package.name(&mut c)?;
        let (kind, inner, flag, size) = head(&mut c, package)?;
        let end = c.at().checked_add(size).filter(|&end| end == self.value.len()).ok_or(Refused::Layout("an array's size"))?;
        let mut rest = Cursor::new(&self.value[..end]);
        rest.seek(c.at())?;
        for _ in 0..count {
            let start = rest.at();
            skip(&mut rest, package)?;
            seen(Tag { name, kind, inner, flag, value: &self.value[start..rest.at()] })?;
        }
        match rest.at() == end {
            true => Ok(()),
            false => Err(Refused::Layout("an array's elements")),
        }
    }
}
