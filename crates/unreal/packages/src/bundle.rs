// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt;
use crate::batch::{batch, run};
use crate::linked::Links;
use crate::versions::Versions;
use crate::header::{spell, Import, Resource, UNVERSIONED};
use crate::{Departures, Export, Name, Header, Scripts};
use std::ops::Range;
use urtext_cursor::{Cursor, Refused};
use urtext_fields::Fields;
use urtext_ids::PackageId;

const EXPORT: usize = 72;
const RESOURCE: usize = 32;
const SERIALIZE: u32 = 1;
// Unreal 4's header is 64 bytes and its names follow at once, so the word at byte 24, their offset, is 64. In Unreal 5
// that word is an offset past the names. There is at least one name, so it is 71 or more.
const FOUR: u32 = 64;
// Unreal 5 has its header's size at the first. Unreal 4 has the place of its names at the second, which tells the two apart,
// and at the third the place and the size of its graph, which ends the header.
const SIZE_AT: usize = 4;
const NAMES_AT: usize = 24;
const GRAPH_AT: usize = 52;
// The header version of 5.8. The next, of Unreal 6, places payloads after the exports.
const NEWEST: u32 = 3;

/// What a package of a container needs to be read and does not hold itself.
#[derive(Clone, Default)]
pub struct Shared<'a> {
    /// The engine's own objects, which name the class of most exports. If `None`, those classes are unknown.
    pub scripts: Option<&'a Scripts>,
    /// The packages this package imports from, as its container's header lists them. Only packages of Unreal 5.0 to 5.2
    /// need it, as all others state their own. If `None`, such a package still opens, but [`Header::unlinked`] is empty
    /// and its imports from other packages stay [`Reference::Unlinked`](crate::Reference::Unlinked).
    pub imported: Option<Vec<PackageId>>,
}

impl fmt::Debug for Shared<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Shared").field("imported", &self.imported).finish_non_exhaustive()
    }
}

struct Maps {
    imports: Range<usize>,
    exports: Range<usize>,
}

impl<'a> Header<'a> {
    /// Returns the size in bytes of a container package's header, given its first [`Header::STARTS`] bytes.
    pub fn header_len(start: &[u8]) -> Result<u64, Refused> {
        let mut c = Cursor::new(start);
        c.seek(SIZE_AT)?;
        let five = c.u32()?;
        c.seek(NAMES_AT)?;
        if c.u32()? != FOUR {
            return Ok(five.into());
        }
        c.seek(GRAPH_AT)?;
        Ok(u64::from(c.u32()?) + u64::from(c.u32()?))
    }

    /// How many bytes from the start of a container's package [`Header::header_len`] needs.
    pub const STARTS: usize = FOUR as usize;

    /// Reads the header of a package from a container, cooked by Unreal Engine 4.26 to 5.8. `bytes` is the whole
    /// package or its header alone, which is enough for [`Header::link`]. If the package states no engine version, the
    /// version is [`Departures::unstated`] or, if that is not set, what the header's layout allows.
    pub fn in_container(bytes: &'a [u8], shared: Shared<'a>, departures: &'a Departures) -> Result<Header<'a>, Refused> {
        let mut c = Cursor::new(bytes);
        c.seek(NAMES_AT)?;
        match c.u32()? {
            FOUR => four(bytes, shared, departures),
            _ => five(bytes, shared, departures),
        }
    }
}

fn four<'a>(bytes: &'a [u8], shared: Shared<'a>, departures: &'a Departures) -> Result<Header<'a>, Refused> {
    let mut c = Cursor::new(bytes);
    let own = Name { index: c.u32()?, number: c.u32()? };
    c.skip(8)?;
    let (flags, cooked) = (c.u32()?, c.u32()?);
    let (names, names_len) = (c.u32()? as usize, c.u32()? as usize);
    c.skip(8)?;
    let [imports, exports, bundles, graph, graph_len] = words(&mut c)?;
    let names = run(within(bytes, names..names.checked_add(names_len).ok_or(Refused::Short)?)?)?;
    let versions = departures.given(false)?.unwrap_or(Versions::LAST_FOUR);
    let links = Links::new(shared.scripts, None);
    let mut package = begun(names, flags, versions, links, own, departures)?;
    package.maps(bytes, Maps { imports: imports..exports, exports: exports..bundles }, cooked)?;

    let mut c = Cursor::new(within(bytes, bundles..graph)?);
    let (mut entries, mut left) = (0, c.left() / 8);
    while entries < left {
        left -= 1;
        let (first, count) = (c.u32()? as usize, c.u32()? as usize);
        if first != entries {
            return Err(Refused::Malformed("a package's bundles"));
        }
        entries = entries.checked_add(count).filter(|&entries| entries <= left).ok_or(Refused::Malformed("a package's bundles"))?;
    }
    let data = graph.checked_add(graph_len).ok_or(Refused::Short)?;
    package.placed(c, data as u64)?;
    package.exports.iter_mut().for_each(|export| if export.public == u64::MAX { export.public = 0 });

    let mut c = Cursor::new(within(bytes, graph..data)?);
    for _ in 0..c.count()? {
        let id = PackageId(c.u64()?);
        c.list(8)?;
        package.linked_to(id, None);
    }
    package.apart()
}

fn five<'a>(bytes: &'a [u8], shared: Shared<'a>, departures: &'a Departures) -> Result<Header<'a>, Refused> {
    let mut c = Cursor::new(bytes);
    let versioned = c.bool()?;
    let header = c.u32()? as usize;
    within(bytes, 0..header)?;
    let own = Name { index: c.u32()?, number: c.u32()? };
    let (flags, cooked) = (c.u32()?, c.u32()?);
    let [hashes, imports, exports, bundles, graph] = words(&mut c)?;
    // From 5.3 on two more offsets follow, neither less than `graph`. In an older header the next word is a name count
    // or a small version number, both less than `graph`.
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
        c.list(20)?;
    }
    // From 5.6 on two more offsets follow, neither less than `exports`. In an older header the name count comes next,
    // which is less, as each name takes ten bytes or more.
    let celled = single && peek(&c)? as usize >= exports;
    let objects = if celled { words::<2>(&mut c)?[0] } else { bundles };
    let names = batch(&mut c)?;
    let resources = resources(&mut c, hashes)?;
    let shown = match &resources {
        Some(_) if celled => Versions::from_to(6, 8),
        Some((true, _)) => Versions::from_to(4, 5),
        Some(_) => Versions::from_to(2, 3),
        None if single => return Err(Refused::unsupported("a package that lists its payloads after its exports")),
        None => Versions::from_to(0, 1),
    };
    let versions = match stated {
        Some(version) => Versions::told(version, true)?,
        None => departures.given(true)?.unwrap_or(shown),
    };
    let hashes = within(bytes, hashes..imports)?.as_chunks().0.iter().map(|hash| u64::from_le_bytes(*hash)).collect();
    let links = Links::new(shared.scripts, Some(hashes));
    let mut package = begun(names, flags, versions, links, own, departures)?;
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
    match !listed || package.hashes().all(|object| package.links.as_ref().is_some_and(|links| links.holds(object))) {
        true => package.apart(),
        false => Err(Refused::Malformed("an imported object")),
    }
}

fn begun<'a>(names: Vec<std::borrow::Cow<'a, str>>, flags: u32, versions: Versions, links: Links<'a>, own: Name, departures: &'a Departures) -> Result<Header<'a>, Refused> {
    let unversioned = flags & UNVERSIONED != 0;
    let mut package = Header { path: None, names, imports: Vec::new(), exports: Vec::new(), header: 0, bulk_start: 0, unversioned, versions, paths_listed: false, links: Some(links), resources: Vec::new(), departures, mappings: None, longer: Default::default() };
    if own.index() >= package.names.len() {
        return Err(Refused::Malformed("a name"));
    }
    package.path = Some(package.spelled(own).into_owned().into());
    Ok(package)
}

impl Header<'_> {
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
        // The cook wrote the payloads after the header and the exports, and a payload's offset may count from there.
        let ends = self.exports.iter().try_fold(i64::from(header), |at, export| at.checked_add_unsigned(export.len));
        self.bulk_start = ends.ok_or(Refused::Malformed("an export's place"))?;
        Ok(())
    }

    // Before 5.3 the exports lie in the order that the export bundles serialize them.
    fn placed(&mut self, mut entries: Cursor, from: u64) -> Result<(), Refused> {
        let mut at = from;
        while entries.left() >= 8 {
            let (n, command) = (entries.u32()?, entries.u32()?);
            if command == SERIALIZE {
                let export = self.exports.get_mut(n as usize).filter(|export| export.start == u64::MAX).ok_or(Refused::Malformed("a package's bundles"))?;
                export.start = at;
                at = at.checked_add(export.len).ok_or(Refused::Malformed("an export's place"))?;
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
    bytes.get(range).ok_or(Refused::Malformed("a map's place"))
}

// The table of payloads fills the gap between the names and the hashes. From 5.4 on padding comes first, after its
// size. Before 5.2 there is no table, and the gap only aligns the hashes to eight bytes.
fn resources(c: &mut Cursor, hashes: usize) -> Result<Option<(bool, Vec<Resource>)>, Refused> {
    let gap = hashes.checked_sub(c.at()).ok_or(Refused::Malformed("a map's place"))?;
    if gap < 8 {
        return Ok(None);
    }
    let first = c.u64()?;
    let padded = gap >= 16 && first < 8;
    let size = if padded { c.skip(first as usize).and_then(|()| c.u64())? } else { first };
    let mut held = Cursor::new(c.take(usize::try_from(size).ok().filter(|&size| size <= hashes.saturating_sub(c.at())).ok_or(Refused::Malformed("a package's payloads"))?)?);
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
