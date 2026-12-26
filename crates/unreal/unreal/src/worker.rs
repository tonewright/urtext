// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt;
use urtext_packages::Unprep;

use urtext_mounted::Reader;

/// What reads a game's packages, keeping its buffers and its decoders from one to the next: one a thread.
#[derive(Default)]
pub struct Worker {
    /// What reads the game's other files.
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
