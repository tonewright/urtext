// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt;
use read_at::ReadAt;
use urtext_mounted::{Mounted, Reader, Refused};
use urtext_names::OBJECTS;
use urtext_classes::{AnimSequence, Buffers, Clip, Level, Lod, Unprep};
use urtext_packages::{Header, Package, Place};

use crate::apart::{beside, part, Apart};
use crate::Game;

/// A package whose header is read. The header tells a caller whether the rest is worth reading.
pub struct Opened<'w, S> {
    pub(crate) header: Header<'w>,
    pub(crate) game: &'w Game<S>,
    // The whole package, if it came from a container and was read together with its header.
    pub(crate) whole: Option<&'w [u8]>,
    pub(crate) work: Work<'w>,
}

impl<S> fmt::Debug for Opened<'_, S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Opened").field("header", &self.header).finish_non_exhaustive()
    }
}

pub(crate) struct Work<'w> {
    pub(crate) reader: &'w mut Reader,
    pub(crate) path: &'w mut String,
    pub(crate) objects: &'w mut Vec<u8>,
    pub(crate) linked: &'w mut Vec<u8>,
    pub(crate) bulk: Apart<'w>,
    pub(crate) optional: Apart<'w>,
    pub(crate) unprep: &'w mut Unprep,
}

/// A package whose objects are read, with access to the data it keeps in other files.
#[non_exhaustive]
pub struct Loaded<'w, S> {
    /// The package, whose objects can now be read.
    pub package: Package<'w>,
    /// Reads the pixels of its textures, the vertices of its meshes and the movement of its animations.
    pub streams: Streams<'w, S>,
}

impl<S> fmt::Debug for Loaded<'_, S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Loaded").field("package", &self.package).finish_non_exhaustive()
    }
}

/// Reads a package's bulk data: the pixels, vertices and movement stored apart from its objects. Data in another file is
/// read when it is asked for, over the data read before it.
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
    /// The package's header.
    pub fn header(&self) -> &Header<'w> {
        &self.header
    }

    /// Names what a container's package imports, by reading the header of each package it imports from. Imports from a
    /// package that no container holds stay unnamed. Does nothing for a pak's package, which names its imports itself.
    pub fn link(&mut self) -> Result<(), Refused> {
        self.game.link(&mut self.header, self.work.reader, self.work.linked)
    }

    /// Reads the package's objects and [links](Opened::link) it. Fails with [`Refused::Missing`], which names the
    /// file, if a pak's has no `.uexp`.
    pub fn load(mut self) -> Result<Loaded<'w, S>, Refused> {
        self.link()?;
        let Opened { header, game, whole, work: Work { reader, path, objects, bulk, optional, unprep, .. } } = self;
        let files = game.files();
        let held = match whole {
            Some(whole) => whole,
            None => {
                let path = if files.chunk_of(path).is_some() { &path[..] } else { beside(path, OBJECTS) };
                if !files.read(path, reader, objects)? {
                    return Err(Refused::Missing(path.to_string().into()));
                }
                &objects[..]
            }
        };
        Ok(Loaded { package: Package::new(header, held), streams: Streams { objects: held, files, reader, path, bulk, optional, unprep } })
    }
}

impl<S: ReadAt> Streams<'_, S> {
    /// Returns the bytes at `place`, or `None` if the cook kept none or the game lacks the file they lie in.
    pub fn at(&mut self, place: Place) -> Result<Option<&[u8]>, Refused> {
        Ok(self.with(place)?.0)
    }

    /// Returns the pixels of `level`, a level of one of the package's textures, as [`Level::pixels`] does. Returns
    /// `None` in the same cases as [`Streams::at`].
    pub fn pixels(&mut self, level: &Level) -> Result<Option<&[u8]>, Refused> {
        let (bytes, unprep) = self.with(level.place)?;
        bytes.map(|bytes| level.pixels(bytes, unprep)).transpose()
    }

    /// Returns the buffers of `lod`, a level of detail of one of the package's meshes, as [`Lod::buffers`] does.
    /// Returns `None` in the same cases as [`Streams::at`].
    pub fn buffers(&mut self, lod: &Lod) -> Result<Option<Buffers<'_>>, Refused> {
        self.at(lod.place)?.map(|bytes| lod.buffers(bytes)).transpose()
    }

    /// Opens the movement of `sequence`, one of the package's animations, as [`AnimSequence::clip`] does. Returns `None`
    /// in the same cases as [`Streams::at`].
    pub fn clip<'a>(&'a mut self, sequence: &'a AnimSequence) -> Result<Option<Clip<'a>>, Refused> {
        self.at(sequence.place)?.map(|bytes| sequence.clip(bytes)).transpose()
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
