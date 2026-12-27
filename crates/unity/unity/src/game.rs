// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt;
use std::ops::Range;
use std::sync::Arc;

use read_at::ReadAt;
use urtext_archive::{Archive, Contents};
use urtext_cursor::{Ranges, Refused};
use urtext_scrambled::ScrambleTables;
use urtext_serialized::SerializedFile;
use urtext_trees::{Reference, Struct, Tree, Trees};

use crate::files::archive;
use crate::index::{same_file, Place};
use crate::{Catalogue, FileId, Worker};

// The most files of one name that are opened to find an object. A real game has a few, but a small archive can list its own
// a million times.
const COPIES: usize = 64;

/// A game's files and what they hold. An [`Indexer`](crate::Indexer) makes one. Any number of threads can read it, each
/// with a [`Worker`].
pub struct Game<S> {
    sources: Vec<S>,
    catalogue: Catalogue,
    tables: Option<ScrambleTables>,
    trees: Trees,
}

/// A serialized file of a [`Game`], opened. A copy is cheap.
#[derive(Clone)]
pub struct Opened {
    at: Located,
    file: Arc<SerializedFile>,
}

/// What a [`Reference`] refers to.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct Target {
    /// The file that holds the object.
    pub file: Opened,
    /// The object's number in it.
    pub id: i64,
    /// The number of files that have this file's name. If there are more than one, the object is the one in the same archive
    /// as the reference, or else in the last file that holds the number.
    pub copies: usize,
}

/// An object's bytes, and the type tree they are stored by.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct Loaded {
    /// How the object is stored.
    pub tree: Arc<Tree>,
    /// All of its bytes.
    pub bytes: Vec<u8>,
}

#[derive(Clone)]
struct Located {
    id: FileId,
    // The archive that holds the file, and the file's number in it.
    archive: Option<(Arc<Archive>, usize)>,
    name: Arc<str>,
}

impl<S> fmt::Debug for Game<S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Game").field("catalogue", &self.catalogue).field("trees", &self.trees).finish_non_exhaustive()
    }
}

impl fmt::Debug for Opened {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Opened").field("name", &self.at.name).field("file", &self.file).finish_non_exhaustive()
    }
}

impl Loaded {
    /// Returns the object's fields. All of its bytes are checked each time, so call it once.
    pub fn fields(&self) -> Result<Struct<'_>, Refused> {
        self.tree.object(&self.bytes)
    }
}

impl Opened {
    /// The file, as the [`Catalogue`] names it.
    pub fn id(&self) -> FileId {
        self.at.id
    }

    /// The file's name.
    pub fn name(&self) -> &str {
        &self.at.name
    }

    /// The file's objects, and the files it refers to.
    pub fn file(&self) -> &SerializedFile {
        &self.file
    }
}

impl<S: ReadAt> Game<S> {
    pub(crate) fn new(sources: Vec<S>, catalogue: Catalogue, tables: Option<ScrambleTables>, trees: Trees) -> Game<S> {
        Game { sources, catalogue, tables, trees }
    }

    /// The game's assets.
    pub fn catalogue(&self) -> &Catalogue {
        &self.catalogue
    }

    /// The type trees of the game's files. [Save](Trees::bytes) them with the pages.
    pub fn trees(&self) -> &Trees {
        &self.trees
    }

    /// Opens a file and reads what it holds, but none of its objects.
    pub fn open(&self, file: FileId, worker: &mut Worker) -> Result<Opened, Refused> {
        if let Some(opened) = worker.find(file) {
            return Ok(opened.clone());
        }
        let at = self.locate(file, worker)?;
        self.opened(at, worker)
    }

    /// Reads the object numbered `id` of an opened file. Fails with [`Refused::NoLayoutOf`] if no file of the game holds its
    /// type tree.
    pub fn load(&self, file: &Opened, id: i64, worker: &mut Worker) -> Result<Loaded, Refused> {
        let object = file.file.find(id).ok_or_else(|| missing(id, file.name()))?;
        let (tree, mut bytes) = (file.file.tree(object.kind, &self.trees)?, Vec::new());
        self.ranges(&file.at, worker, |source| source.range(object.at, object.size as usize, &mut bytes))?;
        Ok(Loaded { tree, bytes })
    }

    /// Finds what `to`, a reference in an object of `from`, refers to. Fails with [`Refused::Missing`] if no file of the game
    /// has the name it states, or none of that name holds the object.
    pub fn follow(&self, from: &Opened, to: Reference, worker: &mut Worker) -> Result<Target, Refused> {
        self.catalogue.place(from.at.id)?;
        let found = |file: Opened, name| Target { file, id: to.id, copies: self.catalogue.files_named(name).len() };
        if to.file == 0 {
            return if from.file.find(to.id).is_some() { Ok(found(from.clone(), from.name())) } else { Err(missing(to.id, from.name())) };
        }
        let name = from.file.external(to.file).ok_or(Refused::Malformed("the file of a reference"))?;
        self.first_named(from, name, worker, |at, worker| {
            let file = self.opened(at, worker)?;
            Ok(file.file.find(to.id).is_some().then(|| found(file, name)))
        })?.ok_or_else(|| missing(to.id, name))
    }

    /// Reads a `range` of the file named `path` into `out`. An object of `from` names such a file for its large data: a
    /// texture's pixels lie at `m_StreamData`, by a path, an offset and a size.
    ///
    /// Fails with [`Refused::Missing`] if no file of the game has that name. Of several, it reads the one in the same archive
    /// as `from`, or else the last.
    pub fn stream(&self, from: &Opened, path: &str, range: Range<u64>, worker: &mut Worker, out: &mut Vec<u8>) -> Result<(), Refused> {
        self.catalogue.place(from.at.id)?;
        let at = self.first_named(from, path, worker, |at, _| Ok(Some(at)))?.ok_or_else(|| Refused::Missing(path.to_string().into()))?;
        let len = range.end.checked_sub(range.start).and_then(|len| usize::try_from(len).ok()).ok_or(Refused::Malformed("a range of a file"))?;
        self.ranges(&at, worker, |source| source.range(range.start, len, out))
    }

    // Returns what `take` makes of the first file named `path` that it does not refuse with `None`: the one in the archive of
    // `from`, then the others from the last. Each is looked at only when it is asked for, as an old copy that is damaged must
    // not hide a good one.
    fn first_named<R>(&self, from: &Opened, path: &str, worker: &mut Worker, mut take: impl FnMut(Located, &mut Worker) -> Result<Option<R>, Refused>) -> Result<Option<R>, Refused> {
        let beside = self.beside(from, path);
        let first = beside.as_ref().map(|at| at.id);
        if let Some(taken) = beside.map(|at| take(at, worker)).transpose()?.flatten() {
            return Ok(Some(taken));
        }
        for (tried, file) in self.catalogue.files_named(path).filter(|&file| Some(file) != first).enumerate() {
            if tried == COPIES {
                return Err(Refused::unsupported("a reference to one of more than 64 files of one name"));
            }
            let at = match worker.find(file) {
                Some(opened) => opened.at.clone(),
                None => self.locate(file, worker)?,
            };
            if !same_file(&at.name, path) {
                continue;
            }
            if let Some(taken) = take(at, worker)? {
                return Ok(Some(taken));
            }
        }
        Ok(None)
    }

    fn beside(&self, from: &Opened, path: &str) -> Option<Located> {
        let (archive, _) = from.at.archive.as_ref()?;
        let (entry, held) = archive.entries().enumerate().find(|(_, held)| same_file(held.path(), path))?;
        Some(Located { id: self.catalogue.beside(from.at.id, entry)?, archive: Some((archive.clone(), entry)), name: held.path().into() })
    }

    fn locate(&self, id: FileId, worker: &mut Worker) -> Result<Located, Refused> {
        Ok(match self.catalogue.place(id)? {
            Place::Loose { name, .. } => Located { id, archive: None, name: name.into() },
            Place::Archived { page, at, entry } => {
                let archive = archive(&self.sources[page], at, self.tables.as_ref(), &mut worker.unpacker)?;
                let name = archive.entries().nth(entry).ok_or(Refused::Malformed("an archive since it was indexed"))?.path().into();
                Located { id, archive: Some((Arc::new(archive), entry)), name }
            }
        })
    }

    fn opened(&self, at: Located, worker: &mut Worker) -> Result<Opened, Refused> {
        if let Some(opened) = worker.find(at.id) {
            return Ok(opened.clone());
        }
        let file = self.ranges(&at, worker, |source| SerializedFile::read(source, &self.trees))?;
        let opened = Opened { at, file: Arc::new(file) };
        worker.keep(opened.clone());
        Ok(opened)
    }

    fn ranges<R>(&self, at: &Located, worker: &mut Worker, read: impl FnOnce(&mut dyn Ranges) -> Result<R, Refused>) -> Result<R, Refused> {
        let (Place::Archived { page, .. } | Place::Loose { page, .. }) = self.catalogue.place(at.id)?;
        let source = &self.sources[page];
        match &at.archive {
            None => read(&mut &(source as &dyn ReadAt)),
            Some((archive, entry)) => read(&mut Contents::new(archive, source, &mut worker.unpacker).member(archive.entries().nth(*entry).expect("was found"))),
        }
    }
}

fn missing(id: i64, file: &str) -> Refused {
    Refused::Missing(format!("a file named {file} that holds object {id}").into())
}
