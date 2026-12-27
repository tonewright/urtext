// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt;

use urtext_cursor::Refused;

use crate::{named, Page};

/// The assets of a whole game, in the order of its pages and then of its files.
///
/// A game often holds several files of one name, after an update or because parts of it are packed twice, and nothing in the
/// files says which one it uses. Every one is listed, and the one in the last page counts as current: put the pages of an
/// update after those it replaces.
#[derive(Clone)]
pub struct Catalogue {
    pages: Vec<Page>,
    // For each page, the number of files and of assets before it, and after the last the number of all.
    before: Vec<(u32, usize)>,
    // The files, in order of the hashes of their names, and those of one name in their own order.
    named: Vec<u32>,
    // A bit for each file that has the name of a later one.
    replaced: Vec<u64>,
    stamp: u32,
}

/// A file of one [`Catalogue`]. Another catalogue refuses it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FileId {
    number: u32,
    stamp: u32,
}

/// An asset in a [`Catalogue`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Asset<'c> {
    /// The file that holds it.
    pub file: FileId,
    /// The object's number in that file.
    pub id: i64,
    /// The number of the engine's class: 28 for `Texture2D`, 43 for `Mesh`.
    pub class: i32,
    /// The name it states. It is empty if it states none, as a `Shader` does, or if the name could not be read: no type tree
    /// of its kind was known, the object is damaged, or its name is not UTF-8.
    pub name: &'c str,
    /// The path that its asset bundle gives it, or an empty string.
    pub path: &'c str,
    /// Whether a later file has the name of the one that holds it.
    pub replaced: bool,
}

/// Where a file of a [`Catalogue`] lies.
#[doc(hidden)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place<'c> {
    /// In an archive.
    Archived {
        /// The number of the page.
        page: usize,
        /// The offset where the archive begins in the page's file.
        at: u64,
        /// The number of the file in the archive.
        entry: usize,
    },
    /// The page's file itself.
    Loose {
        /// The number of the page.
        page: usize,
        /// The file's name.
        name: &'c str,
    },
}

impl fmt::Debug for Catalogue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Catalogue").field("pages", &self.pages.len()).field("files", &self.named.len()).field("assets", &self.len()).finish_non_exhaustive()
    }
}

impl Catalogue {
    /// Puts the pages of a game together. Later pages replace earlier ones.
    pub fn new(pages: Vec<Page>) -> Result<Catalogue, Refused> {
        let (mut before, mut files, mut assets) = (vec![(0, 0)], 0u32, 0);
        for page in &pages {
            files = files.checked_add(page.files() as u32).ok_or(Refused::unsupported("a game of more than 4 billion files"))?;
            assets += page.assets();
            before.push((files, assets));
        }
        let mut hashes: Vec<_> = pages.iter().flat_map(|page| (0..page.files()).map(|n| page.file(n).0)).zip(0..).collect();
        hashes.sort_unstable();
        let mut replaced = vec![0; (files as usize).div_ceil(64)];
        for two in hashes.windows(2).filter(|two| two[0].0 == two[1].0) {
            replaced[two[0].1 as usize / 64] |= 1 << (two[0].1 % 64);
        }
        let sums: Vec<u8> = pages.iter().flat_map(|page| page.sum().to_le_bytes()).collect();
        Ok(Catalogue { named: hashes.into_iter().map(|(_, file)| file).collect(), stamp: cityhasher::hash::<u64>(sums) as u32, pages, before, replaced })
    }

    /// The pages, in the order they were given.
    pub fn pages(&self) -> &[Page] {
        &self.pages
    }

    /// The number of assets.
    pub fn len(&self) -> usize {
        self.before[self.pages.len()].1
    }

    /// Whether there are no assets.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Returns the asset at `index`, for a list that shows a part at a time. [`Catalogue::assets`] is quicker for all.
    pub fn asset(&self, index: usize) -> Option<Asset<'_>> {
        let page = self.before.partition_point(|&(_, assets)| assets <= index).checked_sub(1)?;
        let (held, n) = (self.pages.get(page)?, index - self.before[page].1);
        Some(self.listed(page, partition(held.files(), |file| held.file(file).1 as usize <= n), n))
    }

    /// Returns every asset, in order.
    pub fn assets(&self) -> impl Iterator<Item = Asset<'_>> {
        self.pages.iter().enumerate().flat_map(move |(page, held)| (0..held.files()).flat_map(move |file| held.assets_of(file).map(move |n| self.listed(page, file, n))))
    }

    /// Returns the serialized files in archives that could not be opened, so that none of their assets are listed. Opening one
    /// again says why.
    pub fn unread(&self) -> impl Iterator<Item = FileId> + '_ {
        self.pages.iter().zip(&self.before).flat_map(|(page, before)| page.unread().map(|file| self.id(before.0 + file)))
    }

    /// Returns the files that may be the one that `path` names, the current one first. They are found by a hash of the name, so
    /// the caller compares each file's name by [`same_file`](crate::same_file) once it is open.
    #[doc(hidden)]
    pub fn files_named(&self, path: &str) -> impl ExactSizeIterator<Item = FileId> + '_ {
        let hash = named::hash(path);
        let from = self.named.partition_point(|&file| self.hash(file) < hash);
        let count = self.named[from..].partition_point(|&file| self.hash(file) == hash);
        self.named[from..from + count].iter().rev().map(|&file| self.id(file))
    }

    /// Returns the file numbered `entry` in the archive that holds `file`, if there is one.
    #[doc(hidden)]
    pub fn beside(&self, file: FileId, entry: usize) -> Option<FileId> {
        let Ok(Place::Archived { page, at, entry: own }) = self.place(file) else { return None };
        let found = self.id((file.number as usize - own).checked_add(entry)?.try_into().ok()?);
        Some(found).filter(|&found| self.place(found) == Ok(Place::Archived { page, at, entry }))
    }

    /// Returns where a file lies. Fails with [`Refused::Missing`] if `file` is another catalogue's.
    #[doc(hidden)]
    pub fn place(&self, file: FileId) -> Result<Place<'_>, Refused> {
        if file.stamp != self.stamp || file.number as usize >= self.named.len() {
            return Err(Refused::Missing("the catalogue that lists this file".into()));
        }
        let (page, n) = self.within(file.number);
        let held = &self.pages[page];
        if let Some(name) = held.loose() {
            return Ok(Place::Loose { page, name });
        }
        let archive = partition(held.archives(), |archive| held.archive(archive).1 as usize <= n);
        let first = archive.checked_sub(1).map_or(0, |before| held.archive(before).1 as usize);
        Ok(Place::Archived { page, at: held.archive(archive).0, entry: n - first })
    }

    fn listed(&self, page: usize, file: usize, asset: usize) -> Asset<'_> {
        let (row, file) = (self.pages[page].asset(asset), self.before[page].0 + file as u32);
        let replaced = self.replaced[file as usize / 64] >> (file % 64) & 1 != 0;
        Asset { file: self.id(file), id: row.id, class: row.class, name: row.name, path: row.path, replaced }
    }

    fn id(&self, number: u32) -> FileId {
        FileId { number, stamp: self.stamp }
    }

    fn hash(&self, file: u32) -> u64 {
        let (page, n) = self.within(file);
        self.pages[page].file(n).0
    }

    fn within(&self, file: u32) -> (usize, usize) {
        let page = self.before.partition_point(|&(files, _)| files <= file) - 1;
        (page, (file - self.before[page].0) as usize)
    }
}

fn partition(len: usize, before: impl Fn(usize) -> bool) -> usize {
    let (mut from, mut to) = (0, len);
    while from < to {
        let middle = from + (to - from) / 2;
        if before(middle) { from = middle + 1 } else { to = middle }
    }
    from
}
