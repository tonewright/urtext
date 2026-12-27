// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt;

use urtext_archive::Unpacker;

use crate::{FileId, Opened};

// The files a material and its textures lie in, or a model and its materials.
const KEPT: usize = 16;

/// The buffers and decoders one thread reads a [`Game`](crate::Game) with, and the last files it opened, so that a file
/// which many references lead to is read once. Keep one per thread.
#[derive(Default)]
pub struct Worker {
    pub(crate) unpacker: Unpacker,
    // The last used is the last.
    opened: Vec<Opened>,
}

impl fmt::Debug for Worker {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Worker").field("opened", &self.opened).finish_non_exhaustive()
    }
}

impl Worker {
    pub(crate) fn find(&mut self, file: FileId) -> Option<&Opened> {
        let n = self.opened.iter().rposition(|opened| opened.id() == file)?;
        self.opened[n..].rotate_left(1);
        self.opened.last()
    }

    pub(crate) fn keep(&mut self, opened: Opened) {
        if self.opened.len() == KEPT {
            self.opened.remove(0);
        }
        self.opened.push(opened);
    }
}
