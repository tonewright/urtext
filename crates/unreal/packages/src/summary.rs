// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::package::{place, Import, UNVERSIONED};
use crate::{Departures, Export, Package};
use urtext_cursor::{Cursor, Refused};

const TAG: u32 = 0x9e2a_83c1;
const FILTER_EDITOR_ONLY: u32 = 0x8000_0000;
const VERSIONS: std::ops::RangeInclusive<i32> = 511..=522;
const LOCALIZATION_ID: i32 = 516;
const PACKAGE_OWNER: i32 = 518;
const NON_OUTER_PACKAGE_IMPORT: i32 = 520;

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
            engine,
            guessed: false,
            links: None,
            resources: Vec::new(),
            departures,
            mappings: None,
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
            package.imports.push(Import::Listed { class, outer, name });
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
            let class = place(class).and_then(|at| package.imports.get(at)).copied();
            let start = data.1.checked_sub(package.header).unwrap_or(u64::MAX);
            package.exports.push(Export { class, outer: u32::try_from(outer).ok().and_then(|n| n.checked_sub(1)), name, flags, start, len: data.0, cooked: data.1, public: 0 });
        }
        Ok(package)
    }
}

fn at(c: &mut Cursor, offset: i32) -> Result<(), Refused> {
    c.seek(usize::try_from(offset).map_err(|_| Refused::Layout("a map's place"))?)
}
