// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::Departures;
use std::borrow::Cow;
use urtext_names::one_name;
use urtext_cursor::{Cursor, Refused};

const TAG: u32 = 0x9e2a_83c1;
const FILTER_EDITOR_ONLY: u32 = 0x8000_0000;
const UNVERSIONED: u32 = 0x2000;
const VERSIONS: std::ops::RangeInclusive<i32> = 511..=522;
const LOCALIZATION_ID: i32 = 516;
const PACKAGE_OWNER: i32 = 518;
const NON_OUTER_PACKAGE_IMPORT: i32 = 520;
const CLASS_DEFAULT: u32 = 0x10;

/// A name as a package stores it: an entry of its name map and a number, written after it less one where not zero.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Name {
    index: u32,
    number: u32,
}

impl Name {
    /// Its entry in its package's name map.
    pub fn index(self) -> usize {
        self.index as usize
    }

    /// Whether a number is written after its entry's text.
    pub fn numbered(self) -> bool {
        self.number != 0
    }
}

/// An object a package holds: its class, its name, and where its serialized bytes lie in the package's `.uexp`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Export {
    class: i32,
    outer: i32,
    /// Its name.
    pub name: Name,
    flags: u32,
    data: (u64, u64),
}

impl Export {
    /// Whether it is its class's default object, which holds no data of its own.
    pub fn is_default(&self) -> bool {
        self.flags & CLASS_DEFAULT != 0
    }
}

struct Import {
    class: Name,
    outer: i32,
    name: Name,
}

/// An object a package names by its index: one it imports, by its class and the path and name it has in the package
/// holding it, or one of its own exports, by its number.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reference {
    /// Imported from the package the engine names `package` (`/Game/…/T_Hair_D`).
    Imported {
        /// Its class's name.
        class: String,
        /// The path of the package holding it.
        package: String,
        /// Its own name there.
        name: String,
    },
    /// Its own export of this number.
    Exported(usize),
}

/// A cooked package's `.uasset` read: its names, the classes it imports and the objects it exports.
pub struct Package<'a> {
    names: Vec<Cow<'a, str>>,
    imports: Vec<Import>,
    exports: Vec<Export>,
    header: u64,
    bulk_start: i64,
    unversioned: bool,
    departures: &'a Departures,
}

// The objects an import may lie in, one in another; outers that name each other end here.
const DEEPEST: usize = 64;

impl<'a> Package<'a> {
    /// Reads the summary and maps of a `.uasset` Unreal Engine 4.20 to 4.27 cooked, as `departures` says the
    /// game's engine departs from it.
    pub fn read(uasset: &'a [u8], departures: &'a Departures) -> Result<Package<'a>, Refused> {
        let mut c = Cursor::new(uasset);
        if c.u32()? != TAG {
            return Err(Refused::Magic);
        }
        let legacy = c.i32()?;
        if !(-7..=-6).contains(&legacy) {
            return Err(Refused::Version(legacy.unsigned_abs()));
        }
        c.skip(4)?;
        let engine = match c.i32()? {
            0 => departures.unstated.unwrap_or(0),
            engine => engine,
        };
        if !VERSIONS.contains(&engine) {
            return Err(Refused::Version(engine.unsigned_abs()));
        }
        c.skip(4)?;
        let customs = c.count()?;
        c.skip(customs * 20)?;
        let header = c.i32()?;
        c.fstring()?;
        let flags = c.u32()?;
        let editor = flags & FILTER_EDITOR_ONLY == 0;
        let names = (c.count()?, c.i32()?);
        if editor && engine >= LOCALIZATION_ID {
            c.fstring()?;
        }
        c.skip(8)?;
        let exports = (c.count()?, c.i32()?);
        let imports = (c.count()?, c.i32()?);
        c.skip(4 + 8 + 4 + 4 + 16)?;
        if editor && engine >= PACKAGE_OWNER {
            c.skip(if engine < NON_OUTER_PACKAGE_IMPORT { 32 } else { 16 })?;
        }
        let generations = c.count()?;
        c.skip(generations * 8)?;
        for _ in 0..2 {
            c.skip(10)?;
            c.fstring()?;
        }
        c.skip(4)?;
        if c.count()? != 0 {
            return Err(Refused::Layout("a package compressed in chunks"));
        }
        c.skip(4)?;
        for _ in 0..c.count()? {
            c.fstring()?;
        }
        if legacy > -7 && c.count()? != 0 {
            return Err(Refused::Layout("a package's texture allocations"));
        }
        c.skip(4)?;
        let bulk_start = c.i64()?;
        let mut package = Package {
            names: Vec::new(),
            imports: Vec::new(),
            exports: Vec::new(),
            header: u64::try_from(header).map_err(|_| Refused::Layout("a header's size"))?,
            bulk_start,
            unversioned: flags & UNVERSIONED != 0,
            departures,
        };
        at(&mut c, names.1)?;
        for _ in 0..names.0 {
            package.names.push(c.named()?);
            c.skip(4)?;
        }
        at(&mut c, imports.1)?;
        for _ in 0..imports.0 {
            c.skip(8)?;
            let class = package.name(&mut c)?;
            let outer = c.i32()?;
            let name = package.name(&mut c)?;
            if editor && engine >= NON_OUTER_PACKAGE_IMPORT {
                c.skip(8)?;
            }
            package.imports.push(Import { class, outer, name });
        }
        at(&mut c, exports.1)?;
        for _ in 0..exports.0 {
            let class = c.i32()?;
            c.skip(8)?;
            let outer = c.i32()?;
            let name = package.name(&mut c)?;
            let flags = c.u32()?;
            let data = (c.u64()?, c.u64()?);
            c.skip(4 * 3 + 16 + 4 + 4 * 2 + 4 * 5)?;
            package.exports.push(Export { class, outer, name, flags, data: (data.1, data.0) });
        }
        Ok(package)
    }

    /// The objects it exports.
    pub fn exports(&self) -> &[Export] {
        &self.exports
    }

    /// Its first export of the class named `class` that is not the class's default object.
    pub fn exported(&self, class: &str) -> Option<&Export> {
        self.exports.iter().find(|export| !export.is_default() && self.class(export).is_some_and(|named| one_name(named, class)))
    }

    /// The name of `export`'s class, where the package imports it.
    pub fn class(&self, export: &Export) -> Option<&str> {
        self.class_name(export).map(|name| self.text(name))
    }

    /// [`Package::class`] as the package stores it.
    pub fn class_name(&self, export: &Export) -> Option<Name> {
        let import = usize::try_from(-(export.class as i64) - 1).ok()?;
        self.imports.get(import).map(|import| import.name)
    }

    /// How many entries its name map holds.
    pub fn name_count(&self) -> usize {
        self.names.len()
    }

    /// The texts of its name map, in its order.
    pub fn name_texts(&self) -> impl Iterator<Item = &str> {
        self.names.iter().map(|text| &**text)
    }

    /// The export `export` lies in, by the number its outer index gives.
    pub fn outer(&self, export: &Export) -> Option<usize> {
        usize::try_from(export.outer).ok()?.checked_sub(1)
    }

    /// The object `index` names, as a property or a map holds it: none for null, an index the package does not hold or
    /// an import lying in no package.
    pub fn reference(&self, index: i32) -> Option<Reference> {
        if index > 0 {
            let n = index as usize - 1;
            return (n < self.exports.len()).then_some(Reference::Exported(n));
        }
        let place = |index: i32| usize::try_from(-i64::from(index) - 1).ok();
        let mut import = self.imports.get(place(index)?)?;
        let (class, name) = (self.spelled(import.class), self.spelled(import.name));
        for _ in 0..DEEPEST {
            let outer = self.imports.get(place(import.outer)?)?;
            if outer.outer == 0 {
                return Some(Reference::Imported { class, package: self.spelled(outer.name), name });
            }
            import = outer;
        }
        None
    }

    /// The packages it imports from, by the path the engine names each, in the order it lists them.
    pub fn packages(&self) -> impl Iterator<Item = String> + '_ {
        self.imports.iter().filter(|import| import.outer == 0).map(|import| self.spelled(import.name))
    }

    /// The packages holding every object of the class named `class` it imports.
    pub fn imported_of(&self, class: &str) -> Vec<String> {
        let imported = |reference| match reference {
            Reference::Imported { class: held, package, .. } if one_name(&held, class) => Some(package),
            _ => None,
        };
        (0..self.imports.len() as i32).filter_map(|n| self.reference(-n - 1)).filter_map(imported).collect()
    }

    /// `name`'s text without its number.
    pub fn text(&self, name: Name) -> &str {
        self.names.get(name.index as usize).map_or("", |text| text)
    }

    /// `name` spelled as the engine spells it: its text, and its number less one after an underscore where not zero.
    pub fn spelled(&self, name: Name) -> String {
        spell(self.text(name), name.number)
    }

    /// Whether `name` is `text` with no number, as the engine compares names: ignoring case.
    pub fn is(&self, name: Name, text: &str) -> bool {
        name.number == 0 && one_name(self.text(name), text)
    }

    /// `export`'s serialized bytes, inside the package's `.uexp`.
    pub fn data<'b>(&self, export: &Export, uexp: &'b [u8]) -> Result<&'b [u8], Refused> {
        uexp.get(self.range(export)?).ok_or(Refused::Short)
    }

    pub(crate) fn located<'b>(&self, export: &Export, uexp: &'b [u8]) -> Result<(&'b [u8], u64), Refused> {
        let range = self.range(export)?;
        Ok((uexp.get(range.clone()).ok_or(Refused::Short)?, range.start as u64))
    }

    pub(crate) fn holds(&self, text: &str) -> bool {
        self.names.iter().any(|name| name.eq_ignore_ascii_case(text))
    }

    pub(crate) fn range(&self, export: &Export) -> Result<std::ops::Range<usize>, Refused> {
        let start = export.data.0.checked_sub(self.header).ok_or(Refused::Layout("an export's place"))?;
        let end = start.checked_add(export.data.1).ok_or(Refused::Layout("an export's place"))?;
        Ok(usize::try_from(start).map_err(|_| Refused::Short)?..usize::try_from(end).map_err(|_| Refused::Short)?)
    }

    pub(crate) fn name(&self, c: &mut Cursor) -> Result<Name, Refused> {
        let name = Name { index: c.u32()?, number: c.u32()? };
        match (name.index as usize) < self.names.len() {
            true => Ok(name),
            false => Err(Refused::Layout("a name")),
        }
    }

    pub(crate) fn header(&self) -> u64 {
        self.header
    }

    pub(crate) fn bulk_start(&self) -> i64 {
        self.bulk_start
    }

    pub(crate) fn departures(&self) -> &Departures {
        self.departures
    }

    pub(crate) fn unversioned(&self) -> bool {
        self.unversioned
    }
}

fn at(c: &mut Cursor, offset: i32) -> Result<(), Refused> {
    c.seek(usize::try_from(offset).map_err(|_| Refused::Layout("a map's place"))?)
}

pub(crate) fn spell(text: &str, number: u32) -> String {
    match number {
        0 => text.to_string(),
        n => format!("{text}_{}", n - 1),
    }
}
