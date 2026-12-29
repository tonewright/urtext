// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::io;
use std::mem;
use std::sync::Mutex;

use read_at::ReadAt;

/// A source that records the offset and the length of each read, for a test of what its reader asks for.
#[derive(Debug)]
pub struct Recorded<S> {
    source: S,
    reads: Mutex<Vec<(u64, usize)>>,
}

impl<S> Recorded<S> {
    /// Wraps `source`, of which nothing is read yet.
    pub fn new(source: S) -> Recorded<S> {
        Recorded { source, reads: Mutex::default() }
    }

    /// Returns the reads so far, in order.
    pub fn reads(&self) -> Vec<(u64, usize)> {
        self.reads.lock().expect("no reader panics").clone()
    }

    /// Returns the reads so far, and forgets them.
    pub fn take(&self) -> Vec<(u64, usize)> {
        mem::take(&mut self.reads.lock().expect("no reader panics"))
    }
}

impl<S: ReadAt> ReadAt for Recorded<S> {
    fn read_at(&self, offset: u64, out: &mut [u8]) -> io::Result<()> {
        self.reads.lock().expect("no reader panics").push((offset, out.len()));
        self.source.read_at(offset, out)
    }

    fn len(&self) -> u64 {
        self.source.len()
    }
}
