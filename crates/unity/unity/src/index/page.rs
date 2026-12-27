// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt;
use std::ops::Range;
use std::sync::Arc;

use urtext_cursor::{unsealed, Cursor, Refused};
use urtext_trees::{Kind, Trees};

use super::Wanted;

pub(crate) const MARK: &[u8; 4] = b"UrPg";
// It also changes when a file is refused or read that was not before, or when an archive gives its files in another order, as
// a saved page numbers them by it.
pub(crate) const FORM: u32 = 3;

/// What one file of a game holds, as an index lists it. It is one run of bytes, which are also what a host saves, so that it
/// reads the file again only if the file changed. A copy shares the bytes.
#[derive(Clone)]
pub struct Page {
    bytes: Arc<[u8]>,
    sum: u32,
    source: u64,
    paths: bool,
    classes: Table,
    lacked: Table,
    // The file's name, unless it holds archives.
    loose: Table,
    unread: Table,
    archives: Table,
    files: Table,
    assets: Table,
    text: Table,
}

// Rows of one size in a page's bytes. A game can have a page for each of a hundred thousand files, so this is small.
#[derive(Clone, Copy)]
struct Table {
    at: u32,
    rows: u32,
}

pub(crate) struct Row<'p> {
    pub(crate) id: i64,
    pub(crate) class: i32,
    pub(crate) name: &'p str,
    pub(crate) path: &'p str,
}

impl fmt::Debug for Page {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Page").field("files", &self.files()).field("assets", &self.assets()).finish_non_exhaustive()
    }
}

impl Page {
    // A kind of which no file held a tree, and the digest of the one supplied, or zeros.
    pub(crate) const LACKED: usize = Kind::SIZE + 16;
    // An archive: the offset where it begins, and the number of the page's files up to its last.
    pub(crate) const ARCHIVE: usize = 8 + 4;
    // A file: the hash of its name, and the number of the page's assets up to its last.
    pub(crate) const FILE: usize = 8 + 4;
    // An asset: its number, its class, and where its name and then its path end in the text.
    pub(crate) const ASSET: usize = 8 + 4 + 4 + 4;

    /// Returns the page that [`Page::bytes`] gave.
    ///
    /// Fails if a byte changed, and with [`Refused::Version`] for a page that another version of Urtext wrote in another
    /// form. The file must then be read again.
    pub fn saved(bytes: impl Into<Arc<[u8]>>) -> Result<Page, Refused> {
        let bytes = bytes.into();
        let (body, sum) = unsealed(MARK, FORM, &bytes)?;
        let (start, mut c) = (bytes.len() - body.len(), Cursor::new(body));
        let (source, paths) = (c.u64()?, c.u8()? != 0);
        let mut table = |size: usize| {
            let rows = c.list(size)?;
            let at = u32::try_from(start + c.at() - rows * size).map_err(|_| Refused::Malformed("the size of a saved page"))?;
            Ok::<_, Refused>(Table { at, rows: rows as u32 })
        };
        let page = Page {
            sum,
            source,
            paths,
            classes: table(4)?,
            lacked: table(Page::LACKED)?,
            loose: table(1)?,
            unread: table(4)?,
            archives: table(Page::ARCHIVE)?,
            files: table(Page::FILE)?,
            assets: table(Page::ASSET)?,
            text: table(1)?,
            bytes: bytes.clone(),
        };
        if page.text.at as usize + page.text.rows() == bytes.len() && page.adds_up() { Ok(page) } else { Err(Refused::Malformed("a saved page")) }
    }

    // Whether the tables fit together, which every other method relies on.
    fn adds_up(&self) -> bool {
        let (Ok(text), Ok(loose)) = (std::str::from_utf8(self.held(self.text, 1)), std::str::from_utf8(self.held(self.loose, 1))) else { return false };
        let archives = if loose.is_empty() { rise((0..self.archives()).map(|n| self.archive(n).1), self.files()) } else { self.archives() == 0 && self.files() == 1 };
        let mut ends = (0..self.assets()).flat_map(|n| self.ends(n));
        archives
            && rise((0..self.files()).map(|n| self.file(n).1), self.assets())
            && rise(ends.clone(), text.len())
            && ends.all(|end| text.is_char_boundary(end as usize))
            && self.unread().all(|n| (n as usize) < self.files())
    }

    /// The page as bytes to save. They hold no key and no content of the game but the names of its assets.
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// The size that the file had when it was read.
    pub fn source_len(&self) -> u64 {
        self.source
    }

    pub(crate) fn is_current(&self, wanted: &Wanted, trees: &Trees) -> bool {
        let classes = self.held(self.classes, 4).as_chunks().0.iter().map(|&class| i32::from_le_bytes(class));
        let same = |row: &[u8; Page::LACKED]| {
            let (kind, instead) = row.split_first_chunk().expect("holds a kind");
            trees.instead(&Kind::from_bytes(kind)).is_some_and(|now| now.0 == *instead)
        };
        self.paths == wanted.paths && classes.eq(wanted.classes.iter().copied()) && self.held(self.lacked, Page::LACKED).as_chunks().0.iter().all(same)
    }

    pub(crate) fn sum(&self) -> u32 {
        self.sum
    }

    pub(crate) fn loose(&self) -> Option<&str> {
        Some(self.spelled(self.loose, 0, self.loose.rows)).filter(|name| !name.is_empty())
    }

    pub(crate) fn unread(&self) -> impl Iterator<Item = u32> + '_ {
        self.held(self.unread, 4).as_chunks().0.iter().map(|&file| u32::from_le_bytes(file))
    }

    pub(crate) fn archives(&self) -> usize {
        self.archives.rows()
    }

    pub(crate) fn files(&self) -> usize {
        self.files.rows()
    }

    pub(crate) fn assets(&self) -> usize {
        self.assets.rows()
    }

    pub(crate) fn archive(&self, n: usize) -> (u64, u32) {
        let row: &[u8; Page::ARCHIVE] = self.row(self.archives, n);
        (long(row, 0), word(row, 8))
    }

    pub(crate) fn file(&self, n: usize) -> (u64, u32) {
        let row: &[u8; Page::FILE] = self.row(self.files, n);
        (long(row, 0), word(row, 8))
    }

    // Returns the number of the archive that holds `file`, and the files in it.
    pub(crate) fn holding(&self, file: usize) -> (usize, Range<usize>) {
        let end = |archive| self.archive(archive).1 as usize;
        let archive = partition(self.archives(), |archive| end(archive) <= file);
        (archive, archive.checked_sub(1).map_or(0, end)..end(archive))
    }

    // Returns the file that holds `asset`.
    pub(crate) fn file_of(&self, asset: usize) -> usize {
        partition(self.files(), |file| self.file(file).1 as usize <= asset)
    }

    pub(crate) fn assets_of(&self, file: usize) -> Range<usize> {
        file.checked_sub(1).map_or(0, |before| self.file(before).1 as usize)..self.file(file).1 as usize
    }

    pub(crate) fn asset(&self, n: usize) -> Row<'_> {
        let row: &[u8; Page::ASSET] = self.row(self.assets, n);
        let (from, [name, path]) = (n.checked_sub(1).map_or(0, |before| self.ends(before)[1]), self.ends(n));
        let text = |from: u32, to: u32| self.spelled(self.text, from, to);
        Row { id: long(row, 0) as i64, class: word(row, 8) as i32, name: text(from, name), path: text(name, path) }
    }

    fn ends(&self, asset: usize) -> [u32; 2] {
        let row: &[u8; Page::ASSET] = self.row(self.assets, asset);
        [word(row, 12), word(row, 16)]
    }

    fn held(&self, table: Table, size: usize) -> &[u8] {
        &self.bytes[table.at as usize..][..table.rows() * size]
    }

    fn row<const N: usize>(&self, table: Table, n: usize) -> &[u8; N] {
        self.held(table, N)[n * N..].first_chunk().expect("the page was checked")
    }

    fn spelled(&self, table: Table, from: u32, to: u32) -> &str {
        std::str::from_utf8(&self.held(table, 1)[from as usize..to as usize]).expect("the page was checked")
    }
}

impl Table {
    fn rows(self) -> usize {
        self.rows as usize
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

fn rise(mut ends: impl Iterator<Item = u32>, to: usize) -> bool {
    let mut last = 0;
    ends.all(|end| std::mem::replace(&mut last, end) <= end) && last as usize == to
}

fn word(row: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(*row[at..].first_chunk().expect("lies in the row"))
}

fn long(row: &[u8], at: usize) -> u64 {
    u64::from_le_bytes(*row[at..].first_chunk().expect("lies in the row"))
}
