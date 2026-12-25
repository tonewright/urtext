// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::footer::{Footer, Method, Named};
use crate::{Departures, Entry, Key, Keys};
use read_at::ReadAt;
use urtext_blocks::Codec;
use urtext_cursor::{Cursor, Guid, Refused};

// The first version whose index encodes its entries and keeps its paths apart.
const ENCODED: u32 = 10;
const ROOT: &str = "../../../";
// The place 4.26's directory index gives a delete record, `FPakEntryLocation::Invalid`.
const DELETED: i32 = i32::MIN;

/// A pak opened: its files' paths and where each lies, the key it was opened with kept for its entries.
pub struct Pak {
    pub(crate) guid: Guid,
    pub(crate) key: Option<Key>,
    methods: Vec<Named>,
    departures: Departures,
    records: Option<Method>,
    encoded: Vec<u8>,
    loose: Vec<Entry>,
    paths: String,
    files: Vec<(u32, i32)>,
    deleted: (String, Vec<u32>),
}

/// What decides each name of a folder a `Keep` keeps.
pub type Names<'k> = Box<dyn Fn(&str) -> bool + 'k>;

/// What a walk of a pak's index keeps, asked once of each folder and then of each name in it, and again where an index
/// before version 10, which lists whole paths, comes back to a folder; any `Fn(&str) -> bool` over a file's whole path
/// is one.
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
        let Footer { guid, encrypted, version, index, methods, method } = Footer::read(source, departures.version)?;
        let mut first = [0u8; 16];
        source.read_at(index.0, &mut first)?;
        let key = keys.opening(&first).cloned();
        let lock = if encrypted { Some(key.as_ref().ok_or(Refused::NoKey(guid))?) } else { None };
        let primary = read(source, index, lock)?;
        let records = (version < ENCODED).then_some(method);
        let mut pak = Pak { guid, key: key.clone(), methods, departures, records, encoded: Vec::new(), loose: Vec::new(), paths: String::new(), files: Vec::new(), deleted: Default::default() };
        let mut c = Cursor::new(&primary);
        let mount = c.named().map_err(|_| if lock.is_some() { Refused::WrongKey } else { Refused::Magic })?;
        if !mount.starts_with("../") {
            return Err(if lock.is_some() { Refused::WrongKey } else { Refused::Magic });
        }
        let mount = mount.strip_prefix(ROOT).unwrap_or(&mount).to_string();
        match records {
            Some(written) => pak.hold(&mut c, &mount, written, keep)?,
            None => pak.list(source, &mut c, &mount, lock, keep)?,
        }
        pak.paths.shrink_to_fit();
        pak.files.shrink_to_fit();
        pak.encoded.shrink_to_fit();
        Ok(pak)
    }

    fn hold(&mut self, c: &mut Cursor, mount: &str, written: Method, keep: &dyn Keep) -> Result<(), Refused> {
        let mut left = c.count()?;
        let mut next = |c: &mut Cursor<'_>| -> Result<Option<String>, Refused> {
            let Some(rest) = left.checked_sub(1) else { return Ok(None) };
            left = rest;
            c.named().map(|path| Some(path.strip_prefix('/').map_or_else(|| path.to_string(), String::from)))
        };
        let mut path = next(c)?;
        while let Some(first) = path.take() {
            let within = first.rfind('/').map_or(0, |at| at + 1);
            let folder = format!("{mount}{}", &first[..within]);
            let kept = keep.folder(&folder);
            let mut file = first;
            loop {
                let (from, name) = (c.at(), &file[within..]);
                if Entry::passed(c, written)? {
                    self.deleted.1.push(told(&mut self.deleted.0, &folder, name)?);
                } else if kept.as_ref().is_some_and(|kept| kept(name)) {
                    let at = i32::try_from(self.encoded.len()).map_err(|_| Refused::Layout("an index's records"))?;
                    self.files.push((told(&mut self.paths, &folder, name)?, at));
                    self.encoded.extend_from_slice(c.since(from));
                }
                path = next(c)?;
                match path.take_if(|path| path.rfind('/').map_or(0, |at| at + 1) == within && path[..within] == file[..within]) {
                    Some(beside) => file = beside,
                    None => break,
                }
            }
        }
        Ok(())
    }

    fn list(&mut self, source: &dyn ReadAt, c: &mut Cursor, mount: &str, lock: Option<&Key>, keep: &dyn Keep) -> Result<(), Refused> {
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
        self.encoded = c.take(encoded)?.to_vec();
        for _ in 0..c.count()? {
            if self.departures.bits_reordered {
                return Err(Refused::Layout("an entry not encoded"));
            }
            self.loose.push(Entry::record(c, Method::Word)?);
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
                    self.deleted.1.push(told(&mut self.deleted.0, &folder, &name)?);
                } else if kept.as_ref().is_some_and(|kept| kept(&name)) {
                    self.files.push((told(&mut self.paths, &folder, &name)?, at));
                }
            }
        }
        Ok(())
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
        match self.records {
            Some(written) => Entry::record(&mut c, written),
            None => Entry::encoded(&mut c, &self.departures),
        }
    }

    pub(crate) fn codec(&self, method: u32) -> Result<Codec, Refused> {
        let unread = |name: &str| Refused::Compression(name.to_string());
        let named = self.methods.get(method as usize).ok_or_else(|| unread("unnamed"))?;
        named.codec.ok_or_else(|| unread(&named.name))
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
