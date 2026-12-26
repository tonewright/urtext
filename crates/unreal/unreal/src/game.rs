// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt;
use std::sync::OnceLock;

use read_at::ReadAt;
use urtext_mounted::{ChunkId, ChunkKind, Member, Mounted, PackageId, Ranges, Reader, Refused};
use urtext_packages::{Departures, Header, Mappings, Scripts, Shared};

use crate::apart::Apart;
use crate::opened::{Opened, Work};
use crate::shared::Shaders;
use crate::Worker;

// The most read to name what one package imports. Many chunks may lie in one place, so a small container could else be read
// over and over; a real package's come to a small part of this.
const LINKED: usize = if cfg!(test) { 1 << 18 } else { 1 << 30 };
// What is read of a container's package at first: a block of it, which holds the header of most and the whole of many.
const FIRST: u64 = 64 << 10;

/// A game's files, with what its packages are read by. Any number of threads read it, each with a [`Worker`].
pub struct Game<S> {
    files: Mounted<S>,
    departures: Departures,
    mappings: Option<Mappings>,
    // The engine's own objects, read once a container's package is; none where no container keeps them.
    scripts: OnceLock<Result<Option<Scripts>, Refused>>,
}

impl<S> fmt::Debug for Game<S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Game").field("files", &self.files).field("mapped", &self.mappings.is_some()).finish_non_exhaustive()
    }
}

impl<S: ReadAt> Game<S> {
    /// The game whose files are `files`, its packages departing from the engine's as `departures` says.
    pub fn new(files: Mounted<S>, departures: Departures) -> Game<S> {
        Game { files, departures, mappings: None, scripts: OnceLock::new() }
    }

    /// Reads by `mappings` the properties of the packages that keep no property's name.
    pub fn with_mappings(self, mappings: Mappings) -> Game<S> {
        Game { mappings: Some(mappings), ..self }
    }

    /// Its files.
    pub fn files(&self) -> &Mounted<S> {
        &self.files
    }

    /// The package at `path`, with its header read and no more; none where none is held there. `path` is its file's (its
    /// `.uasset` or `.umap`), or, where no file has it, the one the game names it by (`/Game/…/T_Hair_D`), as a
    /// [`Reference`](urtext_packages::Reference) does. Of a container's, what it imports is not named until it is [linked](Opened::link); refused with
    /// [`Refused::NoScripts`] where the game's global container is not mounted.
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
                Header::in_container(header, Shared { scripts: Some(self.scripts(reader)?.ok_or(Refused::NoScripts)?), imported }, &self.departures)?
            }
        };
        let read = match &self.mappings {
            Some(mappings) => read.with_mappings(mappings),
            None => read,
        };
        let work = Work { reader, path: held, objects, linked, bulk: Apart::new(".ubulk", bulk), optional: Apart::new(".uptnl", optional), unprep };
        Ok(Some(Opened { header: read, game: self, whole: whole.then_some(&header[..]), work }))
    }

    /// The shader library at `path`, a `.ushaderbytecode`; none where none is held there.
    pub fn shaders<'w>(&'w self, path: &'w str, worker: &'w mut Worker) -> Result<Option<Shaders<'w, S>>, Refused> {
        Shaders::of(&self.files, path, &mut worker.reader)
    }

    /// Names what `package` imports from the packages a container holds, read into `out`; one no container holds is passed by.
    pub(crate) fn link(&self, package: &mut Header, reader: &mut Reader, out: &mut Vec<u8>) -> Result<(), Refused> {
        let mut read = 0;
        for id in package.unlinked() {
            let Some(member) = self.files.chunk_member(&ChunkId::new(id.0, 0, ChunkKind::Package), reader) else { continue };
            head(member, out)?;
            read += out.len();
            if read > LINKED {
                return Err(Refused::Layout("the headers of what a package imports"));
            }
            package.link(id, &Header::in_container(out, Shared { scripts: self.scripts(reader)?, imported: None }, &self.departures)?);
        }
        Ok(())
    }

    fn scripts(&self, reader: &mut Reader) -> Result<Option<&Scripts>, Refused> {
        let scripts = match self.scripts.get() {
            Some(scripts) => scripts,
            None => match self.listing(reader) {
                // A source that fails once may not the next time.
                Err(Refused::Io(kind)) => return Err(Refused::Io(kind)),
                read => self.scripts.get_or_init(|| read),
            },
        };
        Ok(scripts.as_ref().map_err(Clone::clone)?.as_ref())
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

// The start of a container's package, its header at the least, and whether that is all of it.
fn head<S: ReadAt>(mut member: Member<S>, out: &mut Vec<u8>) -> Result<bool, Refused> {
    member.range(0, member.len().min(FIRST) as usize, out)?;
    let header = Header::header_len(out)?;
    if header > out.len() as u64 {
        member.range(0, usize::try_from(header).map_err(|_| Refused::Short)?, out)?;
    }
    Ok(out.len() as u64 == member.len())
}
