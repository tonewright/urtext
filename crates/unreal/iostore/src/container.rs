// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt;
use read_at::ReadAt;
use urtext_ids::{ChunkId, ChunkKind};
use urtext_cursor::Refused;
use urtext_fields::Guid;
use urtext_index::{region, unopened, Keep, Key, Keys, Paths};

use crate::directory::walk;
use crate::table::Table;

/// A chunk of a [`Container`]: where it lies, not its bytes. An [`Extractor`](crate::Extractor) reads those.
#[derive(Clone, Copy)]
pub struct Chunk<'c> {
    pub(crate) container: &'c Container,
    pub(crate) n: u32,
}

impl fmt::Debug for Chunk<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Chunk").field("id", &self.id()).finish_non_exhaustive()
    }
}

impl Chunk<'_> {
    /// The chunk's id.
    pub fn id(&self) -> ChunkId {
        let table = &self.container.table;
        let [name @ .., kind] = table.id(self.n as usize);
        ChunkId { name, kind: ChunkKind::told(kind, table.renumbered()) }
    }

    /// The chunk's size in bytes, uncompressed.
    pub fn size(&self) -> u64 {
        self.container.table.extent(self.n as usize).1
    }

    /// The chunk's offset in the container's uncompressed data. The `.ucas` files hold the chunks in this order.
    pub fn place(&self) -> u64 {
        self.container.table.extent(self.n as usize).0
    }
}

/// Returns the name of `.ucas` file `n` of a container, whose `.utoc` file is called `stem` without the extension.
pub fn part_name(stem: &str, n: usize) -> String {
    if n == 0 { format!("{stem}.ucas") } else { format!("{stem}_s{n}.ucas") }
}

/// An opened container: the place of each chunk in the `.ucas` files, the paths of the chunks that are files, and the
/// key that decrypts them.
pub struct Container {
    pub(crate) table: Table,
    pub(crate) key: Option<Key>,
    paths: Paths,
    files: Vec<u32>,
}

impl fmt::Debug for Container {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Container").field("files", &self.len()).finish_non_exhaustive()
    }
}

impl Container {
    /// Reads the table of contents from `toc`, a `.utoc` file, and keeps the paths that `keep` selects. The keys are
    /// tried in order if the container is encrypted.
    ///
    /// Fails with [`Refused::NoKey`] if no key opens an encrypted container. One that lists no paths always fails so,
    /// as nothing in it tells whether a key is right.
    pub fn open(toc: &dyn ReadAt, keys: &Keys, keep: &dyn Keep) -> Result<Container, Refused> {
        let table = Table::read(toc)?;
        let key = match (table.encrypted, table.directory) {
            (false, _) => None,
            (true, None) => return Err(unopened(table.guid)),
            (true, Some((at, _))) => {
                if at + 16 > toc.len() {
                    return Err(Refused::Short);
                }
                let mut first = [0; 16];
                toc.read_at(at, &mut first)?;
                Some(keys.opening(&first).cloned().ok_or_else(|| unopened(table.guid))?)
            }
        };
        let (paths, files) = match table.directory {
            Some(place) => walk(&region(toc, place, key.as_ref())?, table.len(), keep)?,
            None => Default::default(),
        };
        Ok(Container { table, key, paths, files })
    }

    /// The engine's id for the container. Its header chunk has the same number.
    pub fn number(&self) -> u64 {
        self.table.id
    }

    /// The GUID that names the container's key.
    pub fn guid(&self) -> Guid {
        self.table.guid
    }

    /// The number of `.ucas` files, each named by [`part_name`].
    pub fn parts(&self) -> usize {
        self.table.partitions as usize
    }

    /// The number of files kept, which are the chunks with a path.
    pub fn len(&self) -> usize {
        self.paths.len()
    }

    /// Whether no file was kept.
    pub fn is_empty(&self) -> bool {
        self.paths.is_empty()
    }

    /// Returns each file's number, which [`Container::file`] takes, and its path from the root every archive mounts at.
    pub fn paths(&self) -> impl Iterator<Item = (usize, &str)> + '_ {
        self.paths.iter().enumerate()
    }

    /// Returns the path of file `n`, or an empty string if there is no such file.
    pub fn path(&self, n: usize) -> &str {
        self.paths.get(n)
    }

    /// Returns the chunk that holds file `n`.
    pub fn file(&self, n: usize) -> Option<Chunk<'_>> {
        self.files.get(n).map(|&n| Chunk { container: self, n })
    }

    /// Returns every chunk, including those with no path.
    pub fn chunks(&self) -> impl Iterator<Item = Chunk<'_>> + '_ {
        (0..self.table.len() as u32).map(|n| Chunk { container: self, n })
    }

    /// Returns the chunk whose id is `id`.
    pub fn find(&self, id: &ChunkId) -> Option<Chunk<'_>> {
        let mut raw = [0; 12];
        raw[..11].copy_from_slice(&id.name);
        raw[11] = id.kind.number(self.table.renumbered())?;
        self.table.find(&raw).map(|n| Chunk { container: self, n: n as u32 })
    }
}
