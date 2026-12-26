// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt;
use urtext_packages::Unprep;

use urtext_mounted::Reader;

/// The buffers and decoders one thread reads a [`Game`](crate::Game) with. Keep one per thread, as it reuses them.
#[derive(Default)]
pub struct Worker {
    /// Reads the game's files that are not packages, through [`Game::files`](crate::Game::files).
    pub reader: Reader,
    pub(crate) path: String,
    pub(crate) header: Vec<u8>,
    pub(crate) objects: Vec<u8>,
    pub(crate) linked: Vec<u8>,
    pub(crate) bulk: Vec<u8>,
    pub(crate) optional: Vec<u8>,
    pub(crate) unprep: Unprep,
}

impl fmt::Debug for Worker {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Worker").finish_non_exhaustive()
    }
}
