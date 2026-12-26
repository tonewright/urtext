// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::header::{place, Import, Resource, UNVERSIONED};
use crate::versions::Versions;
use crate::{Departures, Export, Header};
use std::borrow::Cow;
use std::ops::RangeInclusive;
use urtext_cursor::{Cursor, Refused};

const TAG: u32 = 0x9e2a_83c1;
const FILTER_EDITOR_ONLY: u32 = 0x8000_0000;
// The forms of a file: the two lowest numbers are Unreal 5's, and the lowest holds its hash.
const FILES: RangeInclusive<i32> = -9..=-6;
const FILE_OF_FIVE: i32 = -8;
const FILE_HASHED: i32 = -9;

const LOCALIZATION_ID: i32 = 516;
const PACKAGE_OWNER: i32 = 518;
const NON_OUTER_PACKAGE_IMPORT: i32 = 520;
const NO_EXPORT_GUID: i32 = 1005;
const INHERITED_EXPORTS: i32 = 1006;
const SOFT_PATHS: i32 = 1008;
const DATA_RESOURCES: i32 = 1009;
const SCRIPT_OFFSETS: i32 = 1010;
const METADATA: i32 = 1014;
const CELLS: i32 = 1015;
const HASHED: i32 = 1016;
const TYPE_HIERARCHIES: i32 = 1018;

// A payload a header lists, by the first form of its table, which every release up to 5.4 writes; 5.5 and those after write
// the second.
const PAYLOAD: usize = 44;
const NUMBERED: i32 = 1013;

const NAME: usize = 8;
// An import to its name's end, and an export to its place's.
const IMPORT: usize = 3 * NAME + 4;
const EXPORT: usize = 4 * 4 + NAME + 4 + 2 * 8;

// A map of a package's header: how many it holds, and where it begins.
#[derive(Clone, Copy)]
struct Map {
    count: usize,
    at: usize,
}

struct Summary<'a> {
    path: Cow<'a, str>,
    flags: u32,
    names: Map,
    // Whether it lists the paths its objects name.
    paths: bool,
    exports: Map,
    imports: Map,
    // Where the map after the exports begins.
    exported: Option<usize>,
    bulk_start: i64,
    resources: Option<usize>,
    end: usize,
}

impl<'a> Header<'a> {
    /// Reads the summary and maps of a `.uasset` Unreal Engine 4.20 to 5.8 cooked, as `departures` says the game's engine
    /// departs from it. An engine version it does not state is `departures`' or, of Unreal 5, what its header shows; refused
    /// where neither says, or where its header is not of the version given.
    pub fn read(uasset: &'a [u8], departures: &'a Departures) -> Result<Header<'a>, Refused> {
        let mut c = Cursor::new(uasset);
        if c.u32()? != TAG {
            return Err(Refused::Magic);
        }
        let file = c.i32()?;
        if !FILES.contains(&file) {
            return Err(Refused::Version(file.unsigned_abs()));
        }
        c.skip(4)?;
        let five = file <= FILE_OF_FIVE;
        let stated = match (c.i32()?, if five { c.i32()? } else { 0 }) {
            (0, 0) => None,
            (of_four, 0) => Some(of_four),
            (_, of_five) => Some(of_five),
        };
        c.skip(4)?;
        let header = if file <= FILE_HASHED {
            c.skip(20)?;
            let header = c.i32()?;
            c.list(20)?;
            header
        } else {
            c.list(20)?;
            c.i32()?
        };
        let (summary, versions) = match stated {
            Some(version) => {
                let told = Versions::told(version, five)?;
                if five && (version >= HASHED) != (file <= FILE_HASHED) {
                    return Err(Refused::Layout("a package's version"));
                }
                (Summary::read(&mut c, file, version)?, told)
            }
            None if five => Summary::fitting(&c, file, departures.given(true)?)?,
            None => {
                let given = departures.given(false)?.ok_or(Refused::Version(0))?;
                (Summary::read(&mut c, file, given.oldest())?, given)
            }
        };
        let mut package = Header {
            path: None,
            names: Vec::new(),
            imports: Vec::new(),
            exports: Vec::new(),
            header: u64::try_from(header).map_err(|_| Refused::Layout("a header's size"))?,
            bulk_start: summary.bulk_start,
            unversioned: summary.flags & UNVERSIONED != 0,
            versions,
            paths_listed: summary.paths,
            links: None,
            resources: Vec::new(),
            departures,
            mappings: None,
            longer: Default::default(),
        };
        package.listed(&mut c, &summary)?;
        // Before Unreal 5 it is a folder no engine reads, `None` in most.
        package.path = five.then_some(summary.path);
        package.apart()
    }

    fn listed(&mut self, c: &mut Cursor<'a>, summary: &Summary) -> Result<(), Refused> {
        let engine = self.versions.oldest();
        c.seek(summary.names.at)?;
        self.names.reserve_exact(room(summary.names, c, 4 + 4));
        for _ in 0..summary.names.count {
            self.names.push(c.named()?);
            c.skip(4)?;
        }
        c.seek(summary.imports.at)?;
        self.imports.reserve_exact(room(summary.imports, c, IMPORT));
        let after = summary.after_import(engine)?;
        for _ in 0..summary.imports.count {
            c.skip(8)?;
            let class = self.name(c)?;
            let outer = c.i32()?;
            let name = self.name(c)?;
            c.skip(after)?;
            self.imports.push(Import::Listed { class, outer, name });
        }
        c.seek(summary.exports.at)?;
        self.exports.reserve_exact(room(summary.exports, c, EXPORT));
        let after = after_export(engine, self.unversioned);
        for _ in 0..summary.exports.count {
            let class = c.i32()?;
            c.skip(8)?;
            let outer = c.i32()?;
            let name = self.name(c)?;
            let flags = c.u32()?;
            let (len, cooked) = (c.u64()?, c.u64()?);
            c.skip(after)?;
            let class = place(class).and_then(|at| self.imports.get(at)).copied();
            let start = cooked.checked_sub(self.header).unwrap_or(u64::MAX);
            self.exports.push(Export { class, outer: u32::try_from(outer).ok().and_then(|n| n.checked_sub(1)), name, flags, start, len, cooked, public: 0 });
        }
        if let Some(at) = summary.resources {
            c.seek(at)?;
            self.payloads(c)?;
        }
        Ok(())
    }

    // The payloads its header lists, whose table's form says more of its version.
    fn payloads(&mut self, c: &mut Cursor) -> Result<(), Refused> {
        let numbered = match c.u32()? {
            1 => false,
            2 => true,
            form => return Err(Refused::Version(form)),
        };
        self.versions = self.versions.narrowed(if numbered { NUMBERED..=i32::MAX } else { 0..=NUMBERED - 1 });
        let count = c.count()?;
        self.resources.reserve_exact(room(Map { count, at: 0 }, c, PAYLOAD));
        for _ in 0..count {
            c.skip(4)?;
            let file = if numbered { c.u8()? } else { 0 };
            let offset = c.u64()?;
            c.skip(8)?;
            let len = c.u64()?;
            c.skip(8 + 4)?;
            self.resources.push(Resource { offset, len, flags: c.u32()?, file });
        }
        Ok(())
    }
}

impl<'a> Summary<'a> {
    // The rest of a summary of `engine`'s, its versions read.
    fn read(c: &mut Cursor<'a>, file: i32, engine: i32) -> Result<Summary<'a>, Refused> {
        let five = engine >= Versions::FIVE;
        let path = if five { c.named()? } else { c.fstring()? };
        let flags = c.u32()?;
        let editor = flags & FILTER_EDITOR_ONLY == 0;
        if five && editor {
            return Err(Refused::unsupported("a package Unreal 5 keeps for its editor"));
        }
        let names = map(c)?;
        let paths = engine >= SOFT_PATHS && map(c)?.count != 0;
        if editor && engine >= LOCALIZATION_ID {
            c.fstring()?;
        }
        c.skip(8)?;
        let (exports, imports) = (map(c)?, map(c)?);
        let cells = if engine >= CELLS { [map(c)?.at, map(c)?.at] } else { [usize::MAX; 2] };
        c.skip(if engine >= METADATA { 4 } else { 0 })?;
        let exported = [cells[0], cells[1], c.u32()? as usize].into_iter().filter(|&at| at >= exports.at).min();
        c.skip(8 + 4 + 4 + if engine >= TYPE_HIERARCHIES { 8 } else { 0 } + if engine < HASHED { 16 } else { 0 })?;
        if editor && engine >= PACKAGE_OWNER {
            c.skip(if engine < NON_OUTER_PACKAGE_IMPORT { 32 } else { 16 })?;
        }
        c.list(8)?;
        for _ in 0..2 {
            c.skip(10)?;
            c.fstring()?;
        }
        c.skip(4)?;
        if c.count()? != 0 {
            return Err(Refused::unsupported("a package compressed in chunks"));
        }
        c.skip(4)?;
        for _ in 0..c.count()? {
            c.fstring()?;
        }
        if file > -7 && c.count()? != 0 {
            return Err(Refused::Layout("a package's texture allocations"));
        }
        c.skip(4)?;
        let bulk_start = c.i64()?;
        let mut summary = Summary { path, flags, names, paths, exports, imports, exported, bulk_start, resources: None, end: 0 };
        if five {
            c.skip(4)?;
            c.list(4)?;
            c.skip(8 + 4 + 8)?;
            if engine >= DATA_RESOURCES {
                summary.resources = usize::try_from(c.i32()?).ok().filter(|&at| at != 0);
            }
            summary.end = c.at();
        }
        Ok(summary)
    }

    // The summary of a package of Unreal 5 that states no version, and what it may be of: `given`, or each release, whose names
    // follow its summary at once and whose exports fill their map.
    fn fitting(c: &Cursor<'a>, file: i32, given: Option<Versions>) -> Result<(Summary<'a>, Versions), Refused> {
        let mut found: Option<(Summary, Versions)> = None;
        for versions in given.into_iter().chain(Versions::fives().filter(|_| given.is_none())) {
            let engine = versions.oldest();
            if (engine >= HASHED) != (file <= FILE_HASHED) {
                continue;
            }
            let Ok(summary) = Summary::read(&mut c.clone(), file, engine) else { continue };
            let export = EXPORT + after_export(engine, summary.flags & UNVERSIONED != 0);
            if summary.end == summary.names.at && summary.exported == Some(summary.exports.at + summary.exports.count * export) {
                found = Some((summary, found.map_or(versions, |(_, first)| first.to(versions))));
            }
        }
        found.ok_or(Refused::Layout("a package's summary"))
    }

    // What an import holds after its name.
    fn after_import(&self, engine: i32) -> Result<usize, Refused> {
        const OWN: usize = 4;
        if engine < Versions::FIVE {
            return Ok(if self.flags & FILTER_EDITOR_ONLY == 0 && engine >= NON_OUTER_PACKAGE_IMPORT { NAME } else { 0 });
        }
        // From 5.8 on one names its package too, and shares its version with 5.7's, which does not.
        if engine < TYPE_HIERARCHIES || self.imports.count == 0 {
            return Ok(OWN);
        }
        match self.exports.at.checked_sub(self.imports.at) {
            Some(len) if len == self.imports.count * (IMPORT + OWN) => Ok(OWN),
            Some(len) if len == self.imports.count * (IMPORT + OWN + NAME) => Ok(OWN + NAME),
            _ => Err(Refused::Layout("a package's imports")),
        }
    }
}

// What an export holds after its place.
fn after_export(engine: i32, unversioned: bool) -> usize {
    let own = if engine >= Versions::FIVE { 4 } else { 0 };
    let guid = if engine < NO_EXPORT_GUID { 16 } else { 0 };
    let inherited = if engine >= INHERITED_EXPORTS { 4 } else { 0 };
    let offsets = if engine >= SCRIPT_OFFSETS && !unversioned { 16 } else { 0 };
    4 * 3 + guid + inherited + 4 + 4 * 2 + own + 4 * 5 + offsets
}

// Room for what `map` lists, each of `size` bytes or more, and no more than the bytes left could fill.
fn room(map: Map, c: &Cursor, size: usize) -> usize {
    map.count.min(c.left() / size)
}

fn map(c: &mut Cursor) -> Result<Map, Refused> {
    let count = c.count()?;
    Ok(Map { count, at: usize::try_from(c.i32()?).map_err(|_| Refused::Layout("a map's place"))? })
}
