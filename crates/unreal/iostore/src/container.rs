// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt;
use read_at::ReadAt;
use urtext_ids::{ChunkId, ChunkKind};
use urtext_cursor::{Guid, Refused};
use urtext_index::{region, Keep, Key, Keys, Paths};

use crate::directory::walk;
use crate::table::Table;

/// A chunk of a container.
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
    /// What names it.
    pub fn id(&self) -> ChunkId {
        let table = &self.container.table;
        let [name @ .., kind] = table.id(self.n as usize);
        ChunkId { name, kind: ChunkKind::told(kind, table.renumbered()) }
    }

    /// How many bytes it holds once read.
    pub fn size(&self) -> u64 {
        self.container.table.extent(self.n as usize).1
    }

    /// Where it begins among all its container's bytes: a disk is read forwards in this order.
    pub fn place(&self) -> u64 {
        self.container.table.extent(self.n as usize).0
    }
}

/// The name of the `.ucas` file that is part `n` of the container whose `.utoc` is named `stem`.
pub fn part_name(stem: &str, n: usize) -> String {
    if n == 0 { format!("{stem}.ucas") } else { format!("{stem}_s{n}.ucas") }
}

/// A container opened from its `.utoc`: where each chunk lies in its `.ucas` files, and the paths of those a file was
/// cooked to, the key it was opened with kept for its chunks.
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
    /// Reads `toc`, a `.utoc`, and keeps the paths `keep` takes; its paths are decrypted where they are encrypted with
    /// the first of `keys` that opens them. Refused where it is encrypted and none does, or it lists no path to try one
    /// on.
    pub fn open(toc: &dyn ReadAt, keys: &Keys, keep: &dyn Keep) -> Result<Container, Refused> {
        let table = Table::read(toc)?;
        let key = match (table.encrypted, table.directory) {
            (false, _) => None,
            (true, None) => return Err(Refused::NoKey(table.guid)),
            (true, Some((at, _))) => {
                if at + 16 > toc.len() {
                    return Err(Refused::Short);
                }
                let mut first = [0; 16];
                toc.read_at(at, &mut first)?;
                Some(keys.opening(&first).cloned().ok_or(Refused::NoKey(table.guid))?)
            }
        };
        let (paths, files) = match table.directory {
            Some(place) => walk(&region(toc, place, key.as_ref())?, table.len(), keep)?,
            None => Default::default(),
        };
        Ok(Container { table, key, paths, files })
    }

    /// The number the engine knows the container by.
    pub fn number(&self) -> u64 {
        self.table.id
    }

    /// The GUID its table names its key by.
    pub fn guid(&self) -> Guid {
        self.table.guid
    }

    /// How many `.ucas` files hold its chunks, each named by [`part_name`].
    pub fn parts(&self) -> usize {
        self.table.partitions as usize
    }

    /// How many files with a path it keeps.
    pub fn len(&self) -> usize {
        self.paths.len()
    }

    /// Whether it keeps none.
    pub fn is_empty(&self) -> bool {
        self.paths.is_empty()
    }

    /// Its files' paths from the root every container mounts at, by the number [`Container::file`] takes.
    pub fn paths(&self) -> impl Iterator<Item = (usize, &str)> + '_ {
        self.paths.iter().enumerate()
    }

    /// File `n`'s path, as [`Container::paths`] gives it; empty for a number past them.
    pub fn path(&self, n: usize) -> &str {
        self.paths.get(n)
    }

    /// The chunk that is file `n`.
    pub fn file(&self, n: usize) -> Option<Chunk<'_>> {
        self.files.get(n).map(|&n| Chunk { container: self, n })
    }

    /// Every chunk, those with no path too.
    pub fn chunks(&self) -> impl Iterator<Item = Chunk<'_>> + '_ {
        (0..self.table.len() as u32).map(|n| Chunk { container: self, n })
    }

    /// The chunk of `id`, by the hash the engine wrote in the table, or by halves where it wrote none.
    pub fn find(&self, id: &ChunkId) -> Option<Chunk<'_>> {
        let mut raw = [0; 12];
        raw[..11].copy_from_slice(&id.name);
        raw[11] = id.kind.number(self.table.renumbered())?;
        self.table.find(&raw).map(|n| Chunk { container: self, n: n as u32 })
    }
}
