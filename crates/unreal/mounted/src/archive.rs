// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::rank::rank;
use crate::reader::Reader;
use read_at::ReadAt;
use std::collections::{HashMap, HashSet};
use std::fmt;
use std::sync::OnceLock;
use urtext_cursor::Refused;
use urtext_iostore::{part_name, ChunkId, Container, Header, ChunkKind};
use urtext_pak::{PakDepartures, Keep, Keys, Pak};

/// A pak or a container of a folder, a [`Mounted`](crate::Mounted) takes once it is [opened](Archive::open).
pub struct Archive<S> {
    name: String,
    source: S,
    // A container's `.ucas` files in order; none of a pak.
    parts: Option<Vec<S>>,
    index: OnceLock<Index>,
}

impl<S> fmt::Debug for Archive<S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Archive").field("name", &self.name).field("open", &self.index.get().is_some()).finish_non_exhaustive()
    }
}

enum Index {
    Pak(Pak),
    Container(Container),
}

pub(crate) enum Layer<S> {
    Pak(S, Pak),
    Container(Shelf<S>),
}

pub(crate) struct Shelf<S> {
    pub(crate) parts: Vec<S>,
    pub(crate) container: Container,
    // Read once a package of it is asked about, or refused; none where it keeps none, or Unreal 4's.
    header: OnceLock<Result<Option<Header>, Refused>>,
}

/// The paks and containers among `files`, one folder's by their names, in the order the engine mounts them: a patch
/// (`…_P.pak`) over every other, a higher patch (`…_2_P.pak`) over a lower, and the rest by name, whatever its case. A
/// container is its `.utoc` with the `.ucas` files named after it; a file of another kind is left out.
pub fn archives<S>(files: impl IntoIterator<Item = (String, S)>) -> Vec<Archive<S>> {
    let (mut heads, mut parts, mut containers) = (Vec::new(), HashMap::new(), HashSet::new());
    for (name, source) in files {
        let lower = name.to_ascii_lowercase();
        match lower.rsplit_once('.') {
            Some((_, "pak")) => heads.push((rank(&name), name, source)),
            Some((stem, "utoc")) => {
                containers.insert(stem.to_string());
                heads.push((rank(&name), name, source));
            }
            Some((_, "ucas")) => _ = parts.insert(lower, source),
            _ => {}
        }
    }
    heads.sort_by(|a, b| a.0.cmp(&b.0));
    let mut whole = |name: String, source| {
        let lower = name.to_ascii_lowercase();
        let parts = lower.strip_suffix(".utoc").map(|stem| {
            let part = |n| Some(part_name(stem, n)).filter(|part| n == 0 || part.strip_suffix(".ucas").is_none_or(|own| !containers.contains(own)));
            (0..).map_while(|n| parts.remove(&part(n)?)).collect()
        });
        Archive { name, source, parts, index: OnceLock::new() }
    };
    heads.into_iter().map(|(_, name, source)| whole(name, source)).collect()
}

impl<S> Archive<S> {
    /// Its file's name.
    pub fn name(&self) -> &str {
        &self.name
    }

    pub(crate) fn layer(self) -> Option<Layer<S>> {
        Some(match (self.index.into_inner()?, self.parts) {
            (Index::Pak(pak), _) => Layer::Pak(self.source, pak),
            (Index::Container(container), parts) => {
                let mut parts = parts.unwrap_or_default();
                parts.truncate(container.parts());
                Layer::Container(Shelf { parts, container, header: OnceLock::new() })
            }
        })
    }
}

impl<S: ReadAt> Archive<S> {
    /// Reads its index, unlocked by the first of `keys` that opens it, keeping the files `keep` takes; `departures` is how
    /// the game's paks differ from the engine's. Refused as not found where a file of a container's chunks is not there. One
    /// that is refused may be asked again, and one already open stays as it is.
    pub fn open(&self, keys: &Keys, departures: PakDepartures, keep: &dyn Keep) -> Result<(), Refused> {
        let index = match &self.parts {
            None => Index::Pak(Pak::open(&self.source, keys, departures, keep)?),
            Some(parts) => {
                let container = Container::open(&self.source, keys, keep)?;
                if parts.len() < container.parts() {
                    return Err(Refused::Io(std::io::ErrorKind::NotFound));
                }
                Index::Container(container)
            }
        };
        _ = self.index.set(index);
        Ok(())
    }
}

impl<S> Layer<S> {
    pub(crate) fn path(&self, file: usize) -> &str {
        match self {
            Layer::Pak(_, pak) => pak.path(file),
            Layer::Container(shelf) => shelf.container.path(file),
        }
    }

    pub(crate) fn len(&self) -> usize {
        match self {
            Layer::Pak(_, pak) => pak.len(),
            Layer::Container(shelf) => shelf.container.len(),
        }
    }

    pub(crate) fn place(&self, file: usize) -> Option<u64> {
        match self {
            Layer::Pak(_, pak) => Some(pak.entry(file).ok()?.data()),
            Layer::Container(shelf) => shelf.container.file(file).map(|chunk| chunk.place()),
        }
    }
}

impl<S: ReadAt> Shelf<S> {
    /// What its header chunk lists of its packages.
    pub(crate) fn header(&self, reader: &mut Reader) -> Result<Option<&Header>, Refused> {
        let header = match self.header.get() {
            Some(header) => header,
            None => match self.listing(reader) {
                // A source that fails once may not the next time.
                Err(Refused::Io(kind)) => return Err(Refused::Io(kind)),
                read => self.header.get_or_init(|| read),
            },
        };
        Ok(header.as_ref().map_err(Clone::clone)?.as_ref())
    }

    fn listing(&self, reader: &mut Reader) -> Result<Option<Header>, Refused> {
        let Some(held) = self.container.find(&ChunkId::new(self.container.number(), 0, ChunkKind::Header)) else { return Ok(None) };
        let mut chunk = Vec::new();
        reader.containers.read(&self.parts, held, &mut chunk)?;
        match Header::read(&chunk) {
            Err(Refused::Magic) => Ok(None),
            read => read.map(Some),
        }
    }
}
