// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt;

use read_at::ReadAt;
use urtext_cursor::Refused;
use urtext_scrambled::ScrambleTables;
use urtext_trees::Trees;

use crate::{Catalogue, Game, Page, Wanted, Worker};

/// Reads a [`Page`] from each file of a game, and makes a [`Game`] of them. Threads can share it.
pub struct Indexer {
    wanted: Wanted,
    tables: Option<ScrambleTables>,
    trees: Trees,
}

impl fmt::Debug for Indexer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Indexer").field("wanted", &self.wanted).field("trees", &self.trees).finish_non_exhaustive()
    }
}

impl Indexer {
    /// Creates an indexer that lists the objects that are `wanted`.
    pub fn new(wanted: Wanted) -> Indexer {
        Indexer { wanted, tables: None, trees: Trees::default() }
    }

    /// Sets the tables that the game scrambled its archives by.
    pub fn with_tables(self, tables: ScrambleTables) -> Indexer {
        Indexer { tables: Some(tables), ..self }
    }

    /// Sets the type trees known already: those [saved](Trees::saved) with the pages of an earlier index. If they are lost,
    /// read every page again: a saved one does not hold the trees of its file. Layouts that were [supplied](Trees::supply)
    /// are not saved, so supply them again.
    pub fn with_trees(self, trees: Trees) -> Indexer {
        Indexer { trees, ..self }
    }

    /// Reads the page of a file: one of archives, a serialized file, or the raw data beside one. `source` holds its bytes, and
    /// `name` is that of the file on disk (`level0`), by which others refer to it. The file's type trees are kept.
    ///
    /// Fails with [`Refused::Magic`] for a file of another kind, with [`Refused::NoKey`] if the game scrambled its archives and
    /// this has not the tables it used, and if `source` itself fails. A file inside an archive that cannot be opened is
    /// [listed as unread](Catalogue::unread), and the others are read.
    pub fn page(&self, name: &str, source: &dyn ReadAt, worker: &mut Worker) -> Result<Page, Refused> {
        Page::read(name, source, &self.wanted, self.tables.as_ref(), &self.trees, &mut worker.unpacker)
    }

    /// Whether reading a page's file again would give the same page, if the file did not change. Ask once every new file is
    /// read, and read again those that are not current: the type tree they lacked may have been in a file read after them.
    pub fn is_current(&self, page: &Page) -> bool {
        page.is_current(&self.wanted, &self.trees)
    }

    /// Returns the game that `files` make up, each with its page. A later file replaces an earlier one, so an update's come
    /// last. Fails if a file is not of the size it had when its page was read. Pages that are not
    /// [current](Indexer::is_current) are taken as they are.
    pub fn game<S: ReadAt>(self, files: Vec<(S, Page)>) -> Result<Game<S>, Refused> {
        if files.iter().any(|(source, page)| source.len() != page.source_len()) {
            return Err(Refused::Malformed("the size of a file since it was indexed"));
        }
        let (sources, pages) = files.into_iter().unzip();
        Ok(Game::new(sources, Catalogue::new(pages)?, self.tables, self.trees))
    }
}
