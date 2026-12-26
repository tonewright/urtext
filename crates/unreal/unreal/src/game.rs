// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt;
use std::sync::OnceLock;

use read_at::ReadAt;
use urtext_mounted::{read_once, ChunkId, ChunkKind, Member, Mounted, PackageId, Ranges, Reader, Refused};
use urtext_packages::{Departures, Header, Mappings, Scripts, Shared};

use crate::apart::Apart;
use crate::opened::{Opened, Work};
use crate::shared::Shaders;
use crate::Worker;

// The most bytes read to name what one package imports; a real package takes a small part of this. Many chunks can
// share the same bytes, so without a limit a small container could have them read over and over.
const LINKED: usize = if cfg!(test) { 1 << 18 } else { 1 << 30 };
// How much of a container's package is read at first: one block, which holds most headers and many whole packages.
const FIRST: u64 = 64 << 10;

/// A game's mounted files, and how to read its packages. Any number of threads can read it, each with a [`Worker`].
pub struct Game<S> {
    files: Mounted<S>,
    departures: Departures,
    mappings: Option<Mappings>,
    // The engine's own objects, read for the first package of a container. `None` if no container holds them.
    scripts: OnceLock<Result<Option<Scripts>, Refused>>,
}

impl<S> fmt::Debug for Game<S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Game").field("files", &self.files).field("mapped", &self.mappings.is_some()).finish_non_exhaustive()
    }
}

impl<S: ReadAt> Game<S> {
    /// Creates a game from its mounted `files`. `departures` says how its packages differ from the stock engine's.
    pub fn new(files: Mounted<S>, departures: Departures) -> Game<S> {
        Game { files, departures, mappings: None, scripts: OnceLock::new() }
    }

    /// Sets the mappings, which give the properties of packages that were cooked without property names.
    pub fn with_mappings(self, mappings: Mappings) -> Game<S> {
        Game { mappings: Some(mappings), ..self }
    }

    /// Returns the mounted files.
    pub fn files(&self) -> &Mounted<S> {
        &self.files
    }

    /// Opens the package at `path` and reads its header only. Returns `None` if there is no such package. `path` is
    /// that of its `.uasset` or `.umap` file, or the name the game gives it (`/Game/…/T_Hair_D`), as in a
    /// [`Reference`](crate::Reference).
    ///
    /// A container's package fails with [`Refused::Missing`] if the game's global container is not mounted. What it
    /// imports from other packages may have no name until [`Opened::link`] or [`Opened::load`] is called.
    pub fn package<'w>(&'w self, path: &str, worker: &'w mut Worker) -> Result<Option<Opened<'w, S>>, Refused> {
        let Some(path) = (if path.starts_with('/') && !self.files.holds(path) { self.files.package_named(path) } else { Some(path) }) else { return Ok(None) };
        let Worker { reader, path: held, header, objects, linked, bulk, optional, unprep } = worker;
        held.clear();
        held.push_str(path);
        let mut whole = false;
        let read = match self.files.chunk_of(path) {
            None if !self.files.read(path, reader, header)? => return Ok(None),
            None => Header::read(header, &self.departures)?,
            Some(id) => {
                let Some(member) = self.files.member(path, reader)? else { return Ok(None) };
                whole = head(member, header)?;
                let imported = self.files.imported(PackageId(id.number()), reader)?;
                Header::in_container(header, Shared { scripts: Some(self.scripts(reader)?.ok_or(Refused::Missing("the game's global container (global.utoc)".into()))?), imported }, &self.departures)?
            }
        };
        let read = match &self.mappings {
            Some(mappings) => read.with_mappings(mappings),
            None => read,
        };
        let work = Work { reader, path: held, objects, linked, bulk: Apart::new(".ubulk", bulk), optional: Apart::new(".uptnl", optional), unprep };
        Ok(Some(Opened { header: read, game: self, whole: whole.then_some(&header[..]), work }))
    }

    /// Opens the shader library at `path`, a `.ushaderbytecode` file. Returns `None` if there is no such file.
    pub fn shaders<'w>(&'w self, path: &'w str, worker: &'w mut Worker) -> Result<Option<Shaders<'w, S>>, Refused> {
        Shaders::of(&self.files, path, &mut worker.reader)
    }

    pub(crate) fn link(&self, package: &mut Header, reader: &mut Reader, out: &mut Vec<u8>) -> Result<(), Refused> {
        let mut read = 0;
        for id in package.unlinked() {
            let Some(member) = self.files.chunk_member(&ChunkId::new(id.0, 0, ChunkKind::Package), reader) else { continue };
            head(member, out)?;
            read += out.len();
            if read > LINKED {
                return Err(Refused::Malformed("the size of the imported packages' headers"));
            }
            package.link(id, &Header::in_container(out, Shared { scripts: self.scripts(reader)?, imported: None }, &self.departures)?);
        }
        Ok(())
    }

    fn scripts(&self, reader: &mut Reader) -> Result<Option<&Scripts>, Refused> {
        read_once(&self.scripts, || self.listing(reader))
    }

    fn listing(&self, reader: &mut Reader) -> Result<Option<Scripts>, Refused> {
        let mut chunk = |kind, out: &mut Vec<u8>| self.files.chunk(&ChunkId::new(0, 0, kind), reader, out);
        let (mut objects, mut names) = (Vec::new(), Vec::new());
        if chunk(ChunkKind::ScriptObjects, &mut objects)? {
            return Scripts::read(&objects).map(Some);
        }
        if !chunk(ChunkKind::Names, &mut names)? || !chunk(ChunkKind::InitialLoad, &mut objects)? {
            return Ok(None);
        }
        Scripts::read_apart(&names, &objects).map(Some)
    }
}

fn head<S: ReadAt>(mut member: Member<S>, out: &mut Vec<u8>) -> Result<bool, Refused> {
    member.range(0, member.len().min(FIRST) as usize, out)?;
    let header = Header::header_len(out)?;
    if header > out.len() as u64 {
        member.range(0, usize::try_from(header).map_err(|_| Refused::Short)?, out)?;
    }
    Ok(out.len() as u64 == member.len())
}
