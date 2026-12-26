// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt;
use read_at::ReadAt;
use urtext_mounted::{Mounted, Reader, Refused};
use urtext_packages::{Buffers, Header, Level, Lod, Package, Place, Unprep};

use crate::apart::{beside, part, Apart};
use crate::Game;

/// A package of a game with its header read: what tells a caller whether it wants the rest.
pub struct Opened<'w, S> {
    /// Its header.
    pub header: Header<'w>,
    pub(crate) game: &'w Game<S>,
    // A container's package that was read whole with its header.
    pub(crate) whole: Option<&'w [u8]>,
    pub(crate) work: Work<'w>,
}

impl<S> fmt::Debug for Opened<'_, S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Opened").field("header", &self.header).finish_non_exhaustive()
    }
}

/// What of a worker goes on reading a package once its header is.
pub(crate) struct Work<'w> {
    pub(crate) reader: &'w mut Reader,
    pub(crate) path: &'w mut String,
    pub(crate) objects: &'w mut Vec<u8>,
    pub(crate) linked: &'w mut Vec<u8>,
    pub(crate) bulk: Apart<'w>,
    pub(crate) optional: Apart<'w>,
    pub(crate) unprep: &'w mut Unprep,
}

/// A package of a game with its objects read, and what lies in other files as it is asked for.
pub struct Loaded<'w, S> {
    /// It, its objects ready to be read.
    pub package: Package<'w>,
    /// What its textures and meshes keep apart from them.
    pub streams: Streams<'w, S>,
}

impl<S> fmt::Debug for Loaded<'_, S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Loaded").field("package", &self.package).finish_non_exhaustive()
    }
}

/// A package's payloads, each read once it is asked for, where it lies in another file, over the one before it.
pub struct Streams<'w, S> {
    objects: &'w [u8],
    files: &'w Mounted<S>,
    reader: &'w mut Reader,
    path: &'w mut String,
    bulk: Apart<'w>,
    optional: Apart<'w>,
    unprep: &'w mut Unprep,
}

impl<S> fmt::Debug for Streams<'_, S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Streams").finish_non_exhaustive()
    }
}

impl<'w, S: ReadAt> Opened<'w, S> {
    /// Names what a container's package imports, by the headers of the packages it imports from: a read of each. A pak's says
    /// so itself.
    pub fn link(&mut self) -> Result<(), Refused> {
        self.game.link(&mut self.header, self.work.reader, self.work.linked)
    }

    /// Reads the rest of it, its objects' bytes, and [links](Opened::link) it. Refused as short where a pak's has no `.uexp`.
    pub fn load(mut self) -> Result<Loaded<'w, S>, Refused> {
        self.link()?;
        let Opened { header, game, whole, work: Work { reader, path, objects, bulk, optional, unprep, .. } } = self;
        let files = game.files();
        let held = match whole {
            Some(whole) => whole,
            None => {
                let there = if files.chunk_of(path).is_some() { files.read(path, reader, objects)? } else { files.read(beside(path, ".uexp"), reader, objects)? };
                if !there {
                    return Err(Refused::Short);
                }
                &objects[..]
            }
        };
        Ok(Loaded { package: Package::new(header, held), streams: Streams { objects: held, files, reader, path, bulk, optional, unprep } })
    }
}

impl<S: ReadAt> Streams<'_, S> {
    /// The bytes at `place`; none where it is nowhere or the file it lies in is not there.
    pub fn at(&mut self, place: Place) -> Result<Option<&[u8]>, Refused> {
        Ok(self.with(place)?.0)
    }

    /// The pixels of `level`, one of the levels of one of its textures, as [`Level::pixels`] gives them; none where the cook
    /// kept no bytes for it or the file it lies in is not there.
    pub fn pixels(&mut self, level: &Level) -> Result<Option<&[u8]>, Refused> {
        let (bytes, unprep) = self.with(level.place)?;
        bytes.map(|bytes| level.pixels(bytes, unprep)).transpose()
    }

    /// The buffers of `lod`, a level of one of its meshes, as [`Lod::buffers`] gives them; none where [`Streams::pixels`]
    /// gives none.
    pub fn buffers(&mut self, lod: &Lod) -> Result<Option<Buffers<'_>>, Refused> {
        self.at(lod.place)?.map(|bytes| lod.buffers(bytes)).transpose()
    }

    fn with(&mut self, place: Place) -> Result<(Option<&[u8]>, &mut Unprep), Refused> {
        let bytes = match place {
            Place::Uexp(offset, len) => Some(part(self.objects, offset, len)?),
            Place::Ubulk(offset, len) => self.bulk.at(self.files, self.path, self.reader, offset, len)?,
            Place::Uptnl(offset, len) => self.optional.at(self.files, self.path, self.reader, offset, len)?,
            _ => None,
        };
        Ok((bytes, self.unprep))
    }
}
