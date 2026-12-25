// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::batch::{batch, run};
use crate::linked::Links;
use crate::package::{spell, Import, Resource, UNVERSIONED};
use crate::{Departures, Export, Name, Package, Scripts};
use std::ops::Range;
use urtext_cursor::{Cursor, Refused};
use urtext_names::PackageId;

const EXPORT: usize = 72;
const RESOURCE: usize = 32;
const SERIALIZE: u32 = 1;
// Unreal 4's header is of this length, and its names follow it at once. In Unreal 5's the word that says so is where the
// names, one at least, have already ended: at 71 or past it.
const FOUR: u32 = 64;
const FIVE: std::ops::RangeInclusive<i32> = 1000..=1018;
// The oldest version of each shape a header has.
const SHAPES: [i32; 4] = [1004, 1009, 1012, 1017];
// The newest header of 5.8; the next, of Unreal 6, places payloads after the exports.
const NEWEST: u32 = 3;
const NEWEST_FOUR: i32 = 522;

/// What a container's packages are read with that they do not hold themselves.
#[derive(Clone, Default)]
pub struct Shared<'a> {
    /// The engine's own objects, which name the class of most exports; without them those classes are not known.
    pub scripts: Option<&'a Scripts>,
    /// The packages this one imports from, as its container's header lists them: read from Unreal 5.0's to 5.2's alone, as
    /// every other states them itself. Without them such a package opens, [`Package::unlinked`] lists none, and what it
    /// imports from another package stays [`Reference::Unlinked`](crate::Reference::Unlinked).
    pub imported: Option<Vec<PackageId>>,
}

struct Maps {
    imports: Range<usize>,
    exports: Range<usize>,
}

impl<'a> Package<'a> {
    /// How many bytes the header of a container's package takes, by the first [`Package::STARTS`] of them.
    pub fn header_len(start: &[u8]) -> Result<u64, Refused> {
        let mut c = Cursor::new(start);
        c.seek(4)?;
        let five = c.u32()?;
        c.seek(24)?;
        if c.u32()? != FOUR {
            return Ok(five.into());
        }
        c.seek(52)?;
        Ok(u64::from(c.u32()?) + u64::from(c.u32()?))
    }

    /// The bytes at the start of a container's package that say how long its header is.
    pub const STARTS: usize = FOUR as usize;

    /// Reads the header of a container's package, as Unreal Engine 4.26 to 5.8 cooked it: `bytes` are the whole package, or
    /// its header alone, which is enough to [`Package::link`] others to it.
    /// An engine version it does not state is `departures`' or, where they give none, the oldest that writes its header so.
    pub fn in_container(bytes: &'a [u8], shared: Shared<'a>, departures: &'a Departures) -> Result<Package<'a>, Refused> {
        let mut c = Cursor::new(bytes);
        c.seek(24)?;
        match c.u32()? {
            FOUR => four(bytes, shared, departures),
            _ => five(bytes, shared, departures),
        }
    }
}

fn four<'a>(bytes: &'a [u8], shared: Shared<'a>, departures: &'a Departures) -> Result<Package<'a>, Refused> {
    let mut c = Cursor::new(bytes);
    let own = Name { index: c.u32()?, number: c.u32()? };
    c.skip(8)?;
    let (flags, cooked) = (c.u32()?, c.u32()?);
    let (names, names_len) = (c.u32()? as usize, c.u32()? as usize);
    c.skip(8)?;
    let [imports, exports, bundles, graph, graph_len] = words(&mut c)?;
    let names = run(within(bytes, names..names.checked_add(names_len).ok_or(Refused::Short)?)?)?;
    let engine = departures.unstated.filter(|engine| *engine < *FIVE.start()).unwrap_or(NEWEST_FOUR);
    let links = Links::new(shared.scripts, None);
    let mut package = begun(names, flags, engine, links, own, departures)?;
    package.maps(bytes, Maps { imports: imports..exports, exports: exports..bundles }, cooked)?;

    let mut c = Cursor::new(within(bytes, bundles..graph)?);
    let (mut entries, mut left) = (0, c.left() / 8);
    while entries < left {
        left -= 1;
        let (first, count) = (c.u32()? as usize, c.u32()? as usize);
        if first != entries {
            return Err(Refused::Layout("a package's bundles"));
        }
        entries = entries.checked_add(count).filter(|&entries| entries <= left).ok_or(Refused::Layout("a package's bundles"))?;
    }
    let data = graph.checked_add(graph_len).ok_or(Refused::Short)?;
    package.placed(c, data as u64)?;
    package.exports.iter_mut().for_each(|export| if export.public == u64::MAX { export.public = 0 });

    let mut c = Cursor::new(within(bytes, graph..data)?);
    for _ in 0..c.count()? {
        let id = PackageId(c.u64()?);
        let arcs = c.count()?;
        c.skip(arcs * 8)?;
        package.linked_to(id, None);
    }
    Ok(package)
}

fn five<'a>(bytes: &'a [u8], shared: Shared<'a>, departures: &'a Departures) -> Result<Package<'a>, Refused> {
    let mut c = Cursor::new(bytes);
    let versioned = c.bool()?;
    let header = c.u32()? as usize;
    within(bytes, 0..header)?;
    let own = Name { index: c.u32()?, number: c.u32()? };
    let (flags, cooked) = (c.u32()?, c.u32()?);
    let [hashes, imports, exports, bundles, graph] = words(&mut c)?;
    // From 5.3 on two more places follow, neither before the graph's; in an older header that word is a count of names or a
    // small version, and both are less than where their graph lies.
    let single = peek(&c)? as usize >= graph;
    let imported = if single { words::<2>(&mut c)?[1] } else { 0 };
    let mut stated = None;
    if versioned {
        let format = c.u32()?;
        if format > NEWEST {
            return Err(Refused::Version(format));
        }
        c.skip(4)?;
        stated = Some(c.i32()?);
        c.skip(4)?;
        let customs = c.count()?;
        c.skip(customs.checked_mul(20).ok_or(Refused::Short)?)?;
    }
    // From 5.6 on two places in the export map follow, where an older header counts its names, of ten bytes or more each.
    let celled = single && peek(&c)? as usize >= exports;
    let objects = if celled { words::<2>(&mut c)?[0] } else { bundles };
    let names = batch(&mut c)?;
    let resources = resources(&mut c, hashes)?;
    let shape = match &resources {
        Some(_) if celled => SHAPES[3],
        Some((true, _)) => SHAPES[2],
        Some(_) => SHAPES[1],
        None if single => return Err(Refused::Layout("a package's payloads, listed after its exports")),
        None => SHAPES[0],
    };
    let told = stated.or(departures.unstated.filter(|engine| engine >= FIVE.start()));
    let engine = told.unwrap_or(shape);
    if !FIVE.contains(&engine) {
        return Err(Refused::Version(engine.unsigned_abs()));
    }
    let hashes = within(bytes, hashes..imports)?.as_chunks().0.iter().map(|hash| u64::from_le_bytes(*hash)).collect();
    let links = Links::new(shared.scripts, Some(hashes));
    let mut package = begun(names, flags, engine, links, own, departures)?;
    package.guessed = told.is_none();
    package.resources = resources.map(|(_, held)| held).unwrap_or_default();
    package.maps(bytes, Maps { imports: imports..exports, exports: exports..objects }, cooked)?;
    if single {
        for export in &mut package.exports {
            export.start = export.cooked.saturating_add(header as u64);
            export.cooked = export.cooked.saturating_add(cooked.into());
        }
        c.seek(imported)?;
        for path in batch(&mut c)? {
            let path = spell(&path, c.u32()?);
            package.linked_to(PackageId::of(&path), Some(path.into_owned()));
        }
    } else {
        package.placed(Cursor::new(within(bytes, bundles..graph)?), header as u64)?;
        shared.imported.iter().flatten().for_each(|&id| package.linked_to(id, None));
    }
    let listed = single || shared.imported.is_some();
    match !listed || package.objects().all(|object| package.links.as_ref().is_some_and(|links| links.holds(object))) {
        true => Ok(package),
        false => Err(Refused::Layout("an imported object")),
    }
}

/// The oldest version whose header is written as `engine`'s is, where that is one of Unreal 5's.
pub(crate) fn shaped(engine: i32) -> Option<i32> {
    SHAPES.into_iter().rev().find(|&shape| shape <= engine).filter(|_| FIVE.contains(&engine))
}

fn begun<'a>(names: Vec<std::borrow::Cow<'a, str>>, flags: u32, engine: i32, mut links: Links<'a>, own: Name, departures: &'a Departures) -> Result<Package<'a>, Refused> {
    let unversioned = flags & UNVERSIONED != 0;
    let mut package = Package { names, imports: Vec::new(), exports: Vec::new(), header: 0, bulk_start: 0, unversioned, engine, guessed: false, links: None, resources: Vec::new(), departures, mappings: None };
    if own.index() >= package.names.len() {
        return Err(Refused::Layout("a name"));
    }
    links.path = package.spelled(own).into_owned();
    package.links = Some(links);
    Ok(package)
}

impl Package<'_> {
    fn linked_to(&mut self, id: PackageId, path: Option<String>) {
        if let Some(links) = &mut self.links {
            links.list(id, path);
        }
    }

    fn maps(&mut self, bytes: &[u8], maps: Maps, header: u32) -> Result<(), Refused> {
        self.imports = within(bytes, maps.imports)?.as_chunks().0.iter().map(|object| Import::Apart(u64::from_le_bytes(*object))).collect();
        let mut c = Cursor::new(within(bytes, maps.exports)?);
        while c.left() >= EXPORT {
            let (cooked, len) = (c.u64()?, c.u64()?);
            let name = self.name(&mut c)?;
            let (outer, class) = (c.u64()?, c.u64()?);
            c.skip(8 + 8)?;
            let (public, flags) = (c.u64()?, c.u32()?);
            c.skip(4)?;
            self.exports.push(Export { class: Some(Import::Apart(class)), outer: u32::try_from(outer).ok(), name, flags, start: u64::MAX, len, cooked, public });
        }
        // Where the cook wrote its payloads, after its header and its exports: an offset may be counted from it.
        let ends = self.exports.iter().try_fold(i64::from(header), |at, export| at.checked_add_unsigned(export.len));
        self.bulk_start = ends.ok_or(Refused::Layout("an export's place"))?;
        Ok(())
    }

    // Before 5.3 the exports lie one after another in the order their bundles serialize them.
    fn placed(&mut self, mut entries: Cursor, from: u64) -> Result<(), Refused> {
        let mut at = from;
        while entries.left() >= 8 {
            let (n, command) = (entries.u32()?, entries.u32()?);
            if command == SERIALIZE {
                let export = self.exports.get_mut(n as usize).filter(|export| export.start == u64::MAX).ok_or(Refused::Layout("a package's bundles"))?;
                export.start = at;
                at = at.checked_add(export.len).ok_or(Refused::Layout("an export's place"))?;
            }
        }
        Ok(())
    }
}

fn words<const N: usize>(c: &mut Cursor) -> Result<[usize; N], Refused> {
    let mut words = [0; N];
    for word in &mut words {
        *word = c.u32()? as usize;
    }
    Ok(words)
}

fn peek(c: &Cursor) -> Result<u32, Refused> {
    c.clone().u32()
}

fn within(bytes: &[u8], range: Range<usize>) -> Result<&[u8], Refused> {
    bytes.get(range).ok_or(Refused::Layout("a map's place"))
}

// The payloads' table fills what lies between the names and the hashes, from 5.4 on after a padding it counts; before 5.2
// nothing does but what aligns the hashes to eight bytes.
fn resources(c: &mut Cursor, hashes: usize) -> Result<Option<(bool, Vec<Resource>)>, Refused> {
    let gap = hashes.checked_sub(c.at()).ok_or(Refused::Layout("a map's place"))?;
    if gap < 8 {
        return Ok(None);
    }
    let first = c.u64()?;
    let padded = gap >= 16 && first < 8;
    let size = if padded { c.skip(first as usize).and_then(|()| c.u64())? } else { first };
    let mut held = Cursor::new(c.take(usize::try_from(size).ok().filter(|&size| size <= hashes.saturating_sub(c.at())).ok_or(Refused::Layout("a package's payloads"))?)?);
    let mut resources = Vec::with_capacity(held.left() / RESOURCE);
    while held.left() >= RESOURCE {
        let offset = held.u64()?;
        held.skip(8)?;
        let (len, flags, file) = (held.u64()?, held.u32()?, held.u8()?);
        held.skip(3)?;
        resources.push(Resource { offset, len, flags, file });
    }
    Ok(Some((padded, resources)))
}
