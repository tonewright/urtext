// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt;
use crate::footer::{Footer, Method};
use crate::{PakDepartures, Entry, Keep, Key, Keys};
use read_at::ReadAt;
use urtext_blocks::Codecs;
use urtext_cursor::{Cursor, Guid, Refused};
use urtext_index::{mount_point, region, Paths};

// The first version whose index encodes its entries and keeps its paths apart.
const ENCODED: u32 = 10;
// The place 4.26's directory index gives a delete record, `FPakEntryLocation::Invalid`.
const DELETED: i32 = i32::MIN;
// The first version whose directory names its files in UTF-8, with no null after them; its folders keep theirs.
const BARE: u32 = 12;

/// A pak opened: its files' paths and where each lies, the key it was opened with kept for its entries.
pub struct Pak {
    pub(crate) guid: Guid,
    pub(crate) key: Option<Key>,
    pub(crate) methods: Codecs,
    departures: PakDepartures,
    records: Option<Method>,
    encoded: Vec<u8>,
    loose: Vec<Entry>,
    paths: Paths,
    places: Vec<i32>,
    deleted: Paths,
}

impl fmt::Debug for Pak {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Pak").field("guid", &self.guid).field("files", &self.len()).finish_non_exhaustive()
    }
}

impl Pak {
    /// Reads `source`'s footer and indexes, decrypted where they are encrypted with the first of `keys` that opens
    /// them, and keeps the files `keep` takes; `departures` is how its game's paks differ.
    pub fn open(source: &dyn ReadAt, keys: &Keys, departures: PakDepartures, keep: &dyn Keep) -> Result<Pak, Refused> {
        let Footer { guid, encrypted, version, index, methods, method } = Footer::read(source, departures.version)?;
        let mut first = [0u8; 16];
        source.read_at(index.0, &mut first)?;
        let key = keys.opening(&first).cloned();
        let lock = if encrypted { Some(key.as_ref().ok_or(Refused::NoKey(guid))?) } else { None };
        let primary = region(source, index, lock)?;
        let records = (version < ENCODED).then_some(method);
        let mut pak = Pak { guid, key: key.clone(), methods, departures, records, encoded: Vec::new(), loose: Vec::new(), paths: Paths::of(primary.len()), places: Vec::new(), deleted: Paths::of(primary.len()) };
        let mut c = Cursor::new(&primary);
        let wrong = || if lock.is_some() { Refused::WrongKey } else { Refused::Magic };
        let mount = mount_point(&c.named().map_err(|_| wrong())?).ok_or_else(wrong)?;
        match records {
            Some(written) => pak.hold(&mut c, &mount, written, keep)?,
            None => pak.list(source, &mut c, &mount, lock, version >= BARE, keep)?,
        }
        pak.paths.shrink();
        pak.places.shrink_to_fit();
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
                    self.deleted.push(&folder, name)?;
                } else if kept.as_ref().is_some_and(|kept| kept(name)) {
                    self.places.push(i32::try_from(self.encoded.len()).map_err(|_| Refused::Layout("an index's records"))?);
                    self.paths.push(&folder, name)?;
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

    fn list(&mut self, source: &dyn ReadAt, c: &mut Cursor, mount: &str, lock: Option<&Key>, bare: bool, keep: &dyn Keep) -> Result<(), Refused> {
        c.skip(4 + 8)?;
        if c.bool()? {
            c.skip(8 + 8 + 20)?;
        }
        if !c.bool()? {
            return Err(Refused::unsupported("a pak with no directory index"));
        }
        let directory = (c.u64()?, c.u64()?);
        c.skip(20)?;
        let encoded = c.count()?;
        self.encoded = c.take(encoded)?.to_vec();
        for _ in 0..c.count()? {
            if self.departures.bits_reordered {
                return Err(Refused::unsupported("an entry not encoded"));
            }
            self.loose.push(Entry::record(c, Method::Word)?);
        }
        let directory = region(source, directory, lock)?;
        (self.paths, self.deleted) = (Paths::of(directory.len()), Paths::of(directory.len()));
        let mut c = Cursor::new(&directory);
        for _ in 0..c.count()? {
            let folder = c.named()?;
            let folder = format!("{mount}{}", folder.strip_prefix('/').unwrap_or(&folder));
            let kept = keep.folder(&folder);
            for _ in 0..c.count()? {
                let name = if bare { c.named_bare()? } else { c.named()? };
                let at = c.i32()?;
                if at == DELETED {
                    self.deleted.push(&folder, &name)?;
                } else if kept.as_ref().is_some_and(|kept| kept(&name)) {
                    self.paths.push(&folder, &name)?;
                    self.places.push(at);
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
        self.paths.len()
    }

    /// Whether it holds none.
    pub fn is_empty(&self) -> bool {
        self.paths.is_empty()
    }

    /// Its files' paths from the root the paks mount at, by the number [`Pak::entry`] takes.
    pub fn paths(&self) -> impl Iterator<Item = (usize, &str)> + '_ {
        self.paths.iter().enumerate()
    }

    /// File `n`'s path, as [`Pak::paths`] gives it; empty for a number past them.
    pub fn path(&self, n: usize) -> &str {
        self.paths.get(n)
    }

    /// The paths of its delete records, whatever `keep` took: a patch pak's word that each file is gone from every pak
    /// mounted under it.
    pub fn deleted(&self) -> impl Iterator<Item = &str> + '_ {
        self.deleted.iter()
    }

    /// Where file `n` lies.
    pub fn entry(&self, n: usize) -> Result<Entry, Refused> {
        let &at = self.places.get(n).ok_or(Refused::Layout("a file number"))?;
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
}
