// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::rank::{patch, rank};
use crate::reader::Reader;
use read_at::ReadAt;
use std::collections::{HashMap, HashSet};
use std::fmt;
use std::sync::OnceLock;
use urtext_cursor::Refused;
use urtext_iostore::{part_name, ChunkId, Container, Header, ChunkKind};
use urtext_pak::{PakDepartures, Keep, Keys, Pak};

/// A pak or an IoStore container. Once it is [opened](Archive::open), a [`Mounted`](crate::Mounted) can take it.
pub struct Archive<S> {
    name: String,
    source: S,
    // A container's `.ucas` files in order. `None` for a pak.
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
    // Read when a package is first looked up. `None` if the container has no header chunk, or one of Unreal 4.
    header: OnceLock<Result<Option<Header>, Refused>>,
}

/// Whether the file named `name` is a pak or a part of an IoStore container, which [`archives`] takes. A folder may hold
/// others, which need not be opened.
pub fn is_archive(name: &str) -> bool {
    name.rsplit_once('.').is_some_and(|(_, end)| ["pak", "utoc", "ucas"].iter().any(|kind| end.eq_ignore_ascii_case(kind)))
}

/// Sorts one folder's files, given by name, into paks and IoStore containers. A container is a `.utoc` file with the
/// `.ucas` files named after it. Files of any other kind are left out.
///
/// The archives are in the order the engine mounts them, later over earlier: patches (`…_P.pak`) after all others, and
/// a patch of a higher number (`…_2_P.pak`) after a lower one. The rest is ordered by name, ignoring case. To mount
/// several folders as the engine does, sort all their archives by [`Archive::patch`], those of a later folder last.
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
    /// The name of the archive's file.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The number of a patch, 0 if its name states none, or `None` for an archive that is no patch. An archive mounts over
    /// those of a lower number in every folder, and a patch over those that are none.
    pub fn patch(&self) -> Option<u32> {
        patch(&self.name.to_ascii_lowercase())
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
    /// Reads the archive's index, so that the archive can be [mounted](crate::Mounted::mount). The first index read is
    /// kept.
    ///
    /// - `keys`: tried in turn on an encrypted index. Fails with [`Refused::NoKey`] if none opens it.
    /// - `departures`: how the game's paks differ from the stock engine's. IoStore containers ignore it.
    /// - `keep`: selects the files to keep. The others cannot be found by path afterwards.
    ///
    /// Fails with [`Refused::Missing`], which names the file, if one of a container's `.ucas` files is missing. After any failure this can be called again.
    pub fn open(&self, keys: &Keys, departures: PakDepartures, keep: &dyn Keep) -> Result<(), Refused> {
        let index = match &self.parts {
            None => Index::Pak(Pak::open(&self.source, keys, departures, keep)?),
            Some(parts) => {
                let container = Container::open(&self.source, keys, keep)?;
                if parts.len() < container.parts() {
                    let stem = self.name.rsplit_once('.').map_or(&*self.name, |(stem, _)| stem);
                    return Err(Refused::Missing(part_name(stem, parts.len()).into()));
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
    pub(crate) fn header(&self, reader: &mut Reader) -> Result<Option<&Header>, Refused> {
        read_once(&self.header, || self.listing(reader))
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

/// Returns the value in `lock`, calling `read` to make it the first time. An error is kept too, except [`Refused::Io`],
/// as the source may succeed the next time.
pub fn read_once<T>(lock: &OnceLock<Result<Option<T>, Refused>>, read: impl FnOnce() -> Result<Option<T>, Refused>) -> Result<Option<&T>, Refused> {
    let held = match lock.get() {
        Some(held) => held,
        None => match read() {
            Err(Refused::Io(kind)) => return Err(Refused::Io(kind)),
            read => lock.get_or_init(|| read),
        },
    };
    Ok(held.as_ref().map_err(Clone::clone)?.as_ref())
}
