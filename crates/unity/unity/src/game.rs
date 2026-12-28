// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt;
use std::ops::Range;
use std::sync::Arc;

use read_at::ReadAt;
use urtext_archive::{Archive, Contents};
use urtext_assets::Data;
use urtext_cursor::{Ranges, Refused};
use urtext_scrambled::ScrambleTables;
use urtext_serialized::SerializedFile;
use urtext_trees::{Reference, Struct, Tree, Trees};

use crate::files::archive;
use crate::index::{same_file, Place};
use crate::opened::Located;
use crate::{Catalogue, FileId, Opened, Worker};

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
    // Tells the game apart from every other.
    token: Arc<()>,
}

// The files of one name that are open, in the order that a reference tries them.
#[derive(Default)]
pub(crate) struct Copies {
    opened: Vec<Opened>,
    // Whether no other has that name.
    all: bool,
}

impl Copies {
    pub(crate) fn len(&self) -> usize {
        self.opened.len()
    }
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

impl<S> fmt::Debug for Game<S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Game").field("catalogue", &self.catalogue).field("trees", &self.trees).finish_non_exhaustive()
    }
}

impl Loaded {
    /// Returns the object's fields. All of its bytes are checked each time, so call it once.
    pub fn fields(&self) -> Result<Struct<'_>, Refused> {
        self.tree.object(&self.bytes)
    }
}

impl<S: ReadAt> Game<S> {
    pub(crate) fn new(sources: Vec<S>, catalogue: Catalogue, tables: Option<ScrambleTables>, trees: Trees) -> Game<S> {
        Game { sources, catalogue, tables, trees, token: Arc::default() }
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
        let at = self.locate(file, worker)?;
        self.opened(at, worker)
    }

    /// Reads the object numbered `id` of an opened file. Fails with [`Refused::NoLayoutOf`] if no file of the game holds its
    /// type tree and none is [supplied](Trees::supply).
    pub fn load(&self, file: &Opened, id: i64, worker: &mut Worker) -> Result<Loaded, Refused> {
        self.holds(file)?;
        let object = file.file.find(id).ok_or_else(|| missing(id, file.name()))?;
        let (tree, mut bytes) = (file.file.tree(object.kind, &self.trees)?, Vec::new());
        self.ranges(&file.at, worker, |source| source.range(object.at, object.size as usize, &mut bytes))?;
        Ok(Loaded { tree, bytes })
    }

    /// Finds what `to`, a reference in an object of `from`, refers to. Fails with [`Refused::Missing`] if no file of the game
    /// has the name it states, or none of that name holds the object.
    pub fn follow(&self, from: &Opened, to: Reference, worker: &mut Worker) -> Result<Target, Refused> {
        self.holds(from)?;
        let name = from.names(to)?;
        let file = self.holding(from, to, &mut Copies::default(), worker)?.ok_or_else(|| missing(to.id, name))?;
        Ok(Target { file, id: to.id, copies: self.catalogue.files_named(name).len() })
    }

    /// Reads a `range` of the file named `path` into `out`. An object of `from` names such a file for its large data: a
    /// texture's pixels lie at `m_StreamData`, by a path, an offset and a size.
    ///
    /// Fails with [`Refused::Missing`] if no file of the game has that name. Of several, it reads the one in the same archive
    /// as `from`, or else the last.
    pub fn stream(&self, from: &Opened, path: &str, range: Range<u64>, worker: &mut Worker, out: &mut Vec<u8>) -> Result<(), Refused> {
        self.holds(from)?;
        let at = self.first_named(from, path, worker, |at, _| Ok(Some(at)))?.ok_or_else(|| Refused::Missing(path.to_string().into()))?;
        let len = range.end.checked_sub(range.start).and_then(|len| usize::try_from(len).ok()).ok_or(Refused::Malformed("a range of a file"))?;
        self.ranges(&at, worker, |source| source.range(range.start, len, out))
    }

    /// Returns the bytes of an asset's `data`: those held in the object itself, or those of the file that it names, read into
    /// `out`. `from` is the file that holds the asset. Fails as [`Game::stream`] does.
    pub fn fetch<'b>(&self, from: &Opened, data: &Data<'b>, worker: &mut Worker, out: &'b mut Vec<u8>) -> Result<&'b [u8], Refused> {
        match data {
            Data::Held(bytes) => Ok(bytes),
            Data::Streamed { path, range } => {
                self.stream(from, path, range.clone(), worker, out)?;
                Ok(out)
            }
        }
    }

    // Returns the file that holds the object that `to` refers to. `copies` are those of its file that were opened for others,
    // and only as many more are opened as it takes.
    pub(crate) fn holding(&self, from: &Opened, to: Reference, copies: &mut Copies, worker: &mut Worker) -> Result<Option<Opened>, Refused> {
        let holds = |file: &Opened| file.file.find(to.id).is_some();
        if to.file == 0 {
            return Ok(Some(from.clone()).filter(holds));
        }
        if let Some(file) = copies.opened.iter().find(|file| holds(file)) {
            return Ok(Some(file.clone()));
        }
        if copies.all {
            return Ok(None);
        }
        let mut seen = 0;
        let found = self.first_named(from, from.names(to)?, worker, |at, worker| {
            seen += 1;
            if seen <= copies.opened.len() {
                return Ok(None);
            }
            let file = self.opened(at, worker)?;
            copies.opened.push(file.clone());
            Ok(Some(file).filter(holds))
        })?;
        copies.all = found.is_none();
        Ok(found)
    }

    pub(crate) fn holds(&self, file: &Opened) -> Result<(), Refused> {
        if Arc::ptr_eq(&file.game, &self.token) { Ok(()) } else { Err(Refused::Missing("the game that opened this file".into())) }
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
            let at = self.locate(file, worker)?;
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
        self.catalogue.beside(from.at.id, path).take(COPIES).find_map(|(id, entry)| {
            let name = archive.entry(entry)?.path();
            same_file(name, path).then(|| Located { id, page: from.at.page, archive: Some((archive.clone(), entry)), name: name.into() })
        })
    }

    fn locate(&self, id: FileId, worker: &mut Worker) -> Result<Located, Refused> {
        let place = self.catalogue.place(id)?;
        if let Some(opened) = worker.kept(&self.token).opened.find(|opened| opened.at.id == id) {
            return Ok(opened.at);
        }
        Ok(match place {
            Place::Loose { page, name } => Located { id, page, archive: None, name: name.into() },
            Place::Archived { page, at, entry } => {
                let archive = self.archive(page, at, worker)?;
                let held = archive.entry(entry).filter(|held| self.catalogue.is_named(id, held.path()));
                let name = held.ok_or(Refused::Malformed("an archive since it was indexed"))?.path().into();
                Located { id, page, archive: Some((archive, entry)), name }
            }
        })
    }

    fn archive(&self, page: usize, at: u64, worker: &mut Worker) -> Result<Arc<Archive>, Refused> {
        if let Some((_, archive)) = worker.kept(&self.token).archives.find(|(of, archive)| *of == page && archive.place().start == at) {
            return Ok(archive);
        }
        let archive = Arc::new(archive(&self.sources[page], at, self.tables.as_ref(), &mut worker.unpacker)?);
        worker.kept(&self.token).archives.keep((page, archive.clone()));
        Ok(archive)
    }

    fn opened(&self, at: Located, worker: &mut Worker) -> Result<Opened, Refused> {
        if let Some(opened) = worker.kept(&self.token).opened.find(|opened| opened.at.id == at.id) {
            return Ok(opened);
        }
        let file = self.ranges(&at, worker, |source| SerializedFile::read(source, &self.trees))?;
        let opened = Opened { game: self.token.clone(), at, file: Arc::new(file) };
        worker.kept(&self.token).opened.keep(opened.clone());
        Ok(opened)
    }

    fn ranges<R>(&self, at: &Located, worker: &mut Worker, read: impl FnOnce(&mut dyn Ranges) -> Result<R, Refused>) -> Result<R, Refused> {
        let source = &self.sources[at.page];
        match &at.archive {
            None => read(&mut &(source as &dyn ReadAt)),
            Some((archive, entry)) => read(&mut Contents::new(archive, source, &mut worker.unpacker).member(archive.entry(*entry).expect("was found"))),
        }
    }
}

fn missing(id: i64, file: &str) -> Refused {
    Refused::Missing(format!("a file named {file} that holds object {id}").into())
}
