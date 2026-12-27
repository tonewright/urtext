// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt;
use std::sync::Arc;

use urtext_archive::Archive;
use urtext_cursor::Refused;
use urtext_serialized::SerializedFile;
use urtext_trees::Reference;

use crate::FileId;

/// A serialized file of a [`Game`](crate::Game), opened. A copy is cheap.
#[derive(Clone)]
pub struct Opened {
    pub(crate) game: Arc<()>,
    pub(crate) at: Located,
    pub(crate) file: Arc<SerializedFile>,
}

#[derive(Clone)]
pub(crate) struct Located {
    pub(crate) id: FileId,
    pub(crate) page: usize,
    // The archive that holds the file, and the file's number in it.
    pub(crate) archive: Option<(Arc<Archive>, usize)>,
    pub(crate) name: Arc<str>,
}

impl fmt::Debug for Opened {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Opened").field("name", &self.at.name).field("file", &self.file).finish_non_exhaustive()
    }
}

impl Opened {
    /// The file, as the [`Catalogue`](crate::Catalogue) names it.
    pub fn id(&self) -> FileId {
        self.at.id
    }

    /// The file's name.
    pub fn name(&self) -> &str {
        &self.at.name
    }

    // The name of the file that `to`, a reference in this one, leads to.
    pub(crate) fn names(&self, to: Reference) -> Result<&str, Refused> {
        if to.file == 0 { Ok(self.name()) } else { self.file.external(to.file).ok_or(Refused::Malformed("the file of a reference")) }
    }

    /// The file's objects, and the files it refers to.
    pub fn file(&self) -> &SerializedFile {
        &self.file
    }
}
