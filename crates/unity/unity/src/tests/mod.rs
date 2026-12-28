// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

mod game;
mod index;
mod joints;

use std::sync::atomic::{AtomicUsize, Ordering};

use read_at::ReadAt;

struct Counted {
    bytes: Vec<u8>,
    reads: AtomicUsize,
}

impl Counted {
    fn new(bytes: &[u8]) -> Counted {
        Counted { bytes: bytes.to_vec(), reads: AtomicUsize::new(0) }
    }

    fn reads(&self) -> usize {
        self.reads.load(Ordering::Relaxed)
    }
}

impl ReadAt for Counted {
    fn read_at(&self, offset: u64, out: &mut [u8]) -> std::io::Result<()> {
        self.reads.fetch_add(1, Ordering::Relaxed);
        self.bytes.read_at(offset, out)
    }

    fn len(&self) -> u64 {
        self.bytes.len() as u64
    }
}
