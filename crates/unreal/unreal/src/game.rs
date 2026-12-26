// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::sync::OnceLock;

use read_at::ReadAt;
use urtext_mounted::{ChunkId, ChunkKind, Member, Mounted, PackageId, Ranges, Reader, Refused};
use urtext_packages::{Departures, Mappings, Package, Scripts, Shared};

use crate::apart::Apart;
use crate::opened::{Opened, Work};
use crate::shaders::Shaders;
use crate::Worker;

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

impl<S: ReadAt> Game<S> {
    /// The game whose files are `files`, its packages departing from the engine's as `departures` says.
    pub fn new(files: Mounted<S>, departures: Departures) -> Game<S> {
        Game { files, departures, mappings: None, scripts: OnceLock::new() }
    }

    /// Reads by `mappings` the properties of the packages that keep no property's name.
    pub fn mapped(self, mappings: Mappings) -> Game<S> {
        Game { mappings: Some(mappings), ..self }
    }

    /// Its files.
    pub fn files(&self) -> &Mounted<S> {
        &self.files
    }

    /// The package at `path`, its `.uasset` or `.umap`, with its header read and no more; none where none is held there. Of a
    /// container's, what it imports is not named until it is [linked](Opened::link).
    pub fn package<'w>(&'w self, path: &str, worker: &'w mut Worker) -> Result<Option<Opened<'w, S>>, Refused> {
        let Worker { reader, path: held, header, objects, linked, bulk, optional, unprep } = worker;
        held.clear();
        held.push_str(path);
        let mut whole = false;
        let package = match self.files.chunk_of(path) {
            None if !self.files.read(path, reader, header)? => return Ok(None),
            None => Package::read(header, &self.departures)?,
            Some(id) => {
                let Some(member) = self.files.member(path, reader)? else { return Ok(None) };
                whole = head(member, header)?;
                let imported = self.files.imported(PackageId(id.number()), reader)?;
                Package::in_container(header, Shared { scripts: self.scripts(reader)?, imported }, &self.departures)?
            }
        };
        let package = match &self.mappings {
            Some(mappings) => package.mapped(mappings),
            None => package,
        };
        let work = Work { reader, path: held, objects, linked, bulk: Apart::new(".ubulk", bulk), optional: Apart::new(".uptnl", optional), unprep };
        Ok(Some(Opened { package, game: self, whole: whole.then_some(&header[..]), work }))
    }

    /// The shader library at `path`, a `.ushaderbytecode`; none where none is held there.
    pub fn shaders<'w>(&'w self, path: &'w str, worker: &'w mut Worker) -> Result<Option<Shaders<'w, S>>, Refused> {
        Shaders::of(&self.files, path, &mut worker.reader)
    }

    /// Names what `package` imports from the packages a container holds, read into `out`; one no container holds is passed by.
    pub(crate) fn link(&self, package: &mut Package, reader: &mut Reader, out: &mut Vec<u8>) -> Result<(), Refused> {
        for id in package.unlinked() {
            let Some(member) = self.files.chunk_member(&ChunkId::new(id.0, 0, ChunkKind::Package), reader) else { continue };
            head(member, out)?;
            package.link(id, &Package::in_container(out, Shared { scripts: self.scripts(reader)?, imported: None }, &self.departures)?);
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
    let header = Package::header_len(out)?;
    if header > out.len() as u64 {
        member.range(0, usize::try_from(header).map_err(|_| Refused::Short)?, out)?;
    }
    Ok(out.len() as u64 == member.len())
}
