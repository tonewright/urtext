// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::{Departures, Entry, Key, Keys};
use read_at::ReadAt;
use urtext_cursor::{Cursor, Guid, Refused};

const FOOTER: usize = 16 + 1 + 4 + 4 + 8 + 8 + 20 + 5 * 32;
const MAGIC: u32 = 0x5a6f_12e1;
const VERSIONS: std::ops::RangeInclusive<u32> = 10..=12;
const ROOT: &str = "../../../";
// The place 4.26's directory index gives a delete record, `FPakEntryLocation::Invalid`.
const DELETED: i32 = i32::MIN;

/// A pak opened: its files' paths and where each lies, the key it was opened with kept for its entries.
pub struct Pak {
    pub(crate) guid: Guid,
    pub(crate) key: Option<Key>,
    methods: Vec<String>,
    departures: Departures,
    encoded: Vec<u8>,
    loose: Vec<Entry>,
    paths: String,
    files: Vec<(u32, i32)>,
    deleted: (String, Vec<u32>),
}

/// What decides each name of a folder a `Keep` keeps.
pub type Names<'k> = Box<dyn Fn(&str) -> bool + 'k>;

/// What a walk of a pak's index keeps, asked once of each folder and then of each name in it; any `Fn(&str) -> bool`
/// over a file's whole path is one.
pub trait Keep: Sync {
    /// What decides the names of `folder`, the mount point and the folder with its `/`; none where it keeps none.
    fn folder<'k>(&'k self, folder: &'k str) -> Option<Names<'k>>;
}

impl<F: Fn(&str) -> bool + Sync> Keep for F {
    fn folder<'k>(&'k self, folder: &'k str) -> Option<Names<'k>> {
        Some(Box::new(move |name: &str| self(&format!("{folder}{name}"))))
    }
}

impl Pak {
    /// Reads `source`'s footer and indexes, decrypted where they are encrypted with the first of `keys` that opens
    /// them, and keeps the files `keep` takes; `departures` is how its game's paks differ.
    pub fn open(source: &dyn ReadAt, keys: &Keys, departures: Departures, keep: &dyn Keep) -> Result<Pak, Refused> {
        let len = source.len();
        let mut footer = [0u8; FOOTER];
        source.read_at(len.checked_sub(FOOTER as u64).ok_or(Refused::Short)?, &mut footer)?;
        let mut c = Cursor::new(&footer);
        let guid = Guid(c.guid()?);
        let encrypted_index = c.u8()? != 0;
        if c.u32()? != MAGIC {
            return Err(Refused::Magic);
        }
        let version = c.u32()?;
        if !VERSIONS.contains(&version) || departures.version.is_some_and(|only| only != version) {
            return Err(Refused::Version(version));
        }
        let index = (c.u64()?, c.u64()?);
        c.skip(20)?;
        let mut methods = vec![String::new()];
        for _ in 0..5 {
            let name = c.take(32)?;
            let end = name.iter().position(|&b| b == 0).unwrap_or(name.len());
            if end > 0 {
                methods.push(String::from_utf8_lossy(&name[..end]).into_owned());
            }
        }
        let mut first = [0u8; 16];
        source.read_at(index.0, &mut first)?;
        let key = keys.opening(&first).cloned();
        let lock = if encrypted_index { Some(key.as_ref().ok_or(Refused::NoKey(guid))?) } else { None };
        let primary = read(source, index, lock)?;
        let mut pak = Pak { guid, key: key.clone(), methods, departures, encoded: Vec::new(), loose: Vec::new(), paths: String::new(), files: Vec::new(), deleted: Default::default() };
        let mut c = Cursor::new(&primary);
        let mount = c.named().map_err(|_| if lock.is_some() { Refused::WrongKey } else { Refused::Magic })?;
        if !mount.starts_with("../") {
            return Err(if lock.is_some() { Refused::WrongKey } else { Refused::Magic });
        }
        let mount = mount.strip_prefix(ROOT).unwrap_or(&mount).to_string();
        c.skip(4 + 8)?;
        if c.bool()? {
            c.skip(8 + 8 + 20)?;
        }
        if !c.bool()? {
            return Err(Refused::Layout("a pak with no directory index"));
        }
        let directory = (c.u64()?, c.u64()?);
        c.skip(20)?;
        let encoded = c.count()?;
        pak.encoded = c.take(encoded)?.to_vec();
        for _ in 0..c.count()? {
            if departures.bits_reordered {
                return Err(Refused::Layout("an entry not encoded"));
            }
            pak.loose.push(Entry::stock(&mut c)?);
        }
        let directory = read(source, directory, lock)?;
        let mut c = Cursor::new(&directory);
        for _ in 0..c.count()? {
            let folder = c.named()?;
            let folder = format!("{mount}{}", folder.strip_prefix('/').unwrap_or(&folder));
            let kept = keep.folder(&folder);
            for _ in 0..c.count()? {
                let name = c.named()?;
                let at = c.i32()?;
                if at == DELETED {
                    pak.deleted.1.push(told(&mut pak.deleted.0, &folder, &name)?);
                } else if kept.as_ref().is_some_and(|kept| kept(&name)) {
                    pak.files.push((told(&mut pak.paths, &folder, &name)?, at));
                }
            }
        }
        pak.paths.shrink_to_fit();
        pak.files.shrink_to_fit();
        Ok(pak)
    }

    /// The GUID its footer names its key by.
    pub fn guid(&self) -> Guid {
        self.guid
    }

    /// How many files it holds.
    pub fn len(&self) -> usize {
        self.files.len()
    }

    /// Whether it holds none.
    pub fn is_empty(&self) -> bool {
        self.files.is_empty()
    }

    /// Its files' paths from the root the paks mount at, by the number [`Pak::entry`] takes.
    pub fn paths(&self) -> impl Iterator<Item = (usize, &str)> + '_ {
        (0..self.files.len()).map(|n| (n, self.path(n)))
    }

    /// File `n`'s path, as [`Pak::paths`] gives it; empty for a number past them.
    pub fn path(&self, n: usize) -> &str {
        let end = |n: usize| self.files.get(n).map_or(self.paths.len(), |(end, _)| *end as usize);
        &self.paths[if n == 0 { 0 } else { end(n - 1) }..end(n)]
    }

    /// The paths of its delete records, whatever `keep` took: a patch pak's word that each file is gone from every pak
    /// mounted under it.
    pub fn deleted(&self) -> impl Iterator<Item = &str> + '_ {
        let starts = std::iter::once(0).chain(self.deleted.1.iter().copied());
        starts.zip(&self.deleted.1).map(|(start, &end)| &self.deleted.0[start as usize..end as usize])
    }

    /// Where file `n` lies.
    pub fn entry(&self, n: usize) -> Result<Entry, Refused> {
        let &(_, at) = self.files.get(n).ok_or(Refused::Layout("a file number"))?;
        if at < 0 {
            return self.loose.get((-(at as i64) - 1) as usize).cloned().ok_or(Refused::Layout("an entry's place"));
        }
        let mut c = Cursor::new(&self.encoded);
        c.seek(at as usize)?;
        Entry::encoded(&mut c, &self.departures)
    }

    pub(crate) fn method(&self, n: u32) -> &str {
        self.methods.get(n as usize).map_or("unnamed", String::as_str)
    }
}

// Paths end to end, each known by where it ends.
fn told(paths: &mut String, folder: &str, name: &str) -> Result<u32, Refused> {
    paths.push_str(folder);
    paths.push_str(name);
    u32::try_from(paths.len()).map_err(|_| Refused::Layout("an index's paths"))
}

fn read(source: &dyn ReadAt, (offset, size): (u64, u64), key: Option<&Key>) -> Result<Vec<u8>, Refused> {
    let fits = offset.checked_add(size).is_some_and(|end| end <= source.len());
    if !fits || key.is_some() && size % 16 != 0 {
        return Err(Refused::Layout("an index's place"));
    }
    let mut bytes = vec![0u8; size as usize];
    source.read_at(offset, &mut bytes)?;
    if let Some(key) = key {
        key.decrypt(&mut bytes);
    }
    Ok(bytes)
}
