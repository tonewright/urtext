// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt;
use crate::footer::{Footer, Method, SHA1};
use crate::entry::{Entry, Stored};
use crate::{Keep, Key, Keys, PakDepartures};
use read_at::ReadAt;
use urtext_cursor::{Cursor, Refused};
use urtext_fields::{Guid, Fields};
use urtext_index::{mount_point, region, unlock, Codecs, Paths};

// From this version an index encodes its entries and keeps its paths in an index of their own.
const ENCODED: u32 = 10;
// The place that 4.26's directory index gives a delete record, `FPakEntryLocation::Invalid`.
const DELETED: i32 = i32::MIN;
// From this version the directory index names files in UTF-8 with no null at the end. Its folders keep the null.
const BARE: u32 = 12;

/// An opened pak: the paths of its files, the place of each, and the key that decrypts them.
pub struct Pak {
    guid: Guid,
    // `None` if the index is not encrypted, as nothing then tells whether a key is right.
    pub(crate) key: Option<Key>,
    pub(crate) methods: Codecs,
    departures: PakDepartures,
    records: Option<Method>,
    encoded: Vec<u8>,
    loose: Vec<Stored>,
    paths: Paths,
    places: Vec<i32>,
    deleted: Paths,
}

// Where the index has a file's entry.
enum Listed<'p> {
    Loose(&'p Stored),
    Encoded(Cursor<'p>),
}

impl fmt::Debug for Pak {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Pak").field("guid", &self.guid).field("files", &self.len()).finish_non_exhaustive()
    }
}

impl Pak {
    /// Reads the footer and the index of the pak in `source`, and keeps the files that `keep` selects. `departures`
    /// says how the game's paks differ from the stock engine's. The keys are tried in order if the index is encrypted,
    /// and this fails with [`Refused::NoKey`], which names the pak's [`Pak::guid`], if none opens it.
    pub fn open(source: &dyn ReadAt, keys: &Keys, departures: PakDepartures, keep: &dyn Keep) -> Result<Pak, Refused> {
        let Footer { guid, encrypted, version, index, methods, method } = Footer::read(source, departures.version)?;
        let key = if encrypted { Some(unlock(source, index.0, keys, guid)?) } else { None };
        let lock = key.as_ref();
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
                if Stored::passed(c, written)? {
                    self.deleted.push(&folder, name)?;
                } else if kept.as_ref().is_some_and(|kept| kept(name)) {
                    self.places.push(i32::try_from(self.encoded.len()).map_err(|_| Refused::Malformed("an index's records"))?);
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
        // The count of files, and the seed of the hashes of their paths.
        c.skip(4 + 8)?;
        if c.bool()? {
            // The place and the hash of an index of those hashes.
            c.skip(8 + 8 + SHA1)?;
        }
        if !c.bool()? {
            return Err(Refused::unsupported("a pak with no directory index"));
        }
        let directory = (c.u64()?, c.u64()?);
        c.skip(SHA1)?;
        self.encoded = c.elements(1)?.1.to_vec();
        for _ in 0..c.count()? {
            if self.departures.bits_reordered {
                return Err(Refused::unsupported("a pak entry that is not encoded"));
            }
            self.loose.push(Stored::record(c, Method::Word)?);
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

    /// The GUID that names the pak's key.
    pub fn guid(&self) -> Guid {
        self.guid
    }

    /// The number of files kept.
    pub fn len(&self) -> usize {
        self.paths.len()
    }

    /// Whether no file was kept.
    pub fn is_empty(&self) -> bool {
        self.paths.is_empty()
    }

    /// Returns each file's number, which [`Pak::entry`] takes, and its path from the root every pak mounts at.
    pub fn paths(&self) -> impl Iterator<Item = (usize, &str)> + '_ {
        self.paths.iter().enumerate()
    }

    /// Returns the path of file `n`, or an empty string if there is no such file.
    pub fn path(&self, n: usize) -> &str {
        self.paths.get(n)
    }

    /// Returns the paths that a patch pak deletes from the paks mounted below it, whether or not `keep` selected them.
    pub fn deleted(&self) -> impl Iterator<Item = &str> + '_ {
        self.deleted.iter()
    }

    /// Returns the entry of file `n`. Fails with [`Refused::Malformed`] if there is no such file.
    pub fn entry(&self, n: usize) -> Result<Entry<'_>, Refused> {
        let stored = match self.listed(n)? {
            Listed::Loose(stored) => stored.clone(),
            Listed::Encoded(mut c) => match self.records {
                Some(written) => Stored::record(&mut c, written)?,
                None => Stored::encoded(&mut c, &self.departures)?,
            },
        };
        Ok(Entry { pak: self, stored })
    }

    /// Returns where file `n` lies in the pak, which orders the files as they lie. It costs less than [`Pak::entry`].
    pub fn place(&self, n: usize) -> Result<u64, Refused> {
        match self.listed(n)? {
            Listed::Loose(stored) => Ok(stored.data),
            Listed::Encoded(mut c) if self.records.is_some() => c.u64(),
            Listed::Encoded(mut c) => Stored::encoded_place(&mut c, &self.departures),
        }
    }

    fn listed(&self, n: usize) -> Result<Listed<'_>, Refused> {
        let &at = self.places.get(n).ok_or(Refused::Malformed("a file number"))?;
        if at < 0 {
            return self.loose.get((-(at as i64) - 1) as usize).map(Listed::Loose).ok_or(Refused::Malformed("an entry's place"));
        }
        let mut c = Cursor::new(&self.encoded);
        c.seek(at as usize)?;
        Ok(Listed::Encoded(c))
    }
}
