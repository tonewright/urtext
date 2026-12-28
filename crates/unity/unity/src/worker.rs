// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt;
use std::sync::Arc;

use urtext_archive::{Archive, Unpacker};

use crate::Opened;

// The files a material and its textures lie in, or a model and its materials.
const KEPT: usize = 16;

/// The buffers and decoders one thread reads a [`Game`](crate::Game) with. Keep one per thread.
///
/// It also keeps what the last 16 files and archives it opened hold, but not their objects, so that a file which many
/// references lead to is read once. It lets go of them when it is given to another game. Of the packed blocks it decoded, it
/// keeps what an [`Unpacker`](crate::files::Unpacker) does: 4 MB, or one larger block.
#[derive(Default)]
pub struct Worker {
    pub(crate) unpacker: Unpacker,
    game: Arc<()>,
    kept: Kept,
}

#[derive(Default)]
pub(crate) struct Kept {
    pub(crate) opened: Last<Opened>,
    // Each with the number of the page that lists it.
    pub(crate) archives: Last<(usize, Arc<Archive>)>,
}

// The values used last, the latest at the end.
pub(crate) struct Last<T>(Vec<T>);

impl fmt::Debug for Worker {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Worker").field("opened", &self.kept.opened.0).finish_non_exhaustive()
    }
}

impl Worker {
    // What it keeps of `game`. A `FileId` can be the same in two versions of a game that list the same assets.
    pub(crate) fn kept(&mut self, game: &Arc<()>) -> &mut Kept {
        if !Arc::ptr_eq(&self.game, game) {
            (self.game, self.kept) = (game.clone(), Kept::default());
        }
        &mut self.kept
    }
}

impl<T> Default for Last<T> {
    fn default() -> Self {
        Last(Vec::new())
    }
}

impl<T: Clone> Last<T> {
    pub(crate) fn find(&mut self, is: impl Fn(&T) -> bool) -> Option<T> {
        let n = self.0.iter().rposition(is)?;
        self.0[n..].rotate_left(1);
        self.0.last().cloned()
    }

    pub(crate) fn keep(&mut self, value: T) {
        if self.0.len() == KEPT {
            self.0.remove(0);
        }
        self.0.push(value);
    }
}
