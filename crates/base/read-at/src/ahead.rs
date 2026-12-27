// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt;
use std::io;
use std::sync::{Mutex, PoisonError};

use crate::ReadAt;

/// Reads a source in windows of one size, for a reader that goes forward in small steps. A step inside the last window is
/// copied from it, so that many small steps cost one call of the system.
pub struct Ahead<'s> {
    source: &'s dyn ReadAt,
    window: usize,
    held: Mutex<Held>,
}

#[derive(Default)]
struct Held {
    at: u64,
    bytes: Vec<u8>,
}

impl fmt::Debug for Ahead<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Ahead").field("window", &self.window).finish_non_exhaustive()
    }
}

impl<'s> Ahead<'s> {
    /// Creates a reader of `source` in windows of `window` bytes.
    pub fn new(source: &'s dyn ReadAt, window: usize) -> Ahead<'s> {
        Ahead { source, window, held: Mutex::default() }
    }
}

impl ReadAt for Ahead<'_> {
    fn read_at(&self, offset: u64, out: &mut [u8]) -> io::Result<()> {
        let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        let from = usize::try_from(offset.wrapping_sub(held.at)).unwrap_or(usize::MAX);
        let found = held.bytes.get(from..).unwrap_or_default();
        let (known, rest) = out.split_at_mut(found.len().min(out.len()));
        known.copy_from_slice(&found[..known.len()]);
        if rest.is_empty() {
            return Ok(());
        }
        let at = offset.checked_add(known.len() as u64).ok_or(io::ErrorKind::UnexpectedEof)?;
        let window = self.source.len().saturating_sub(at).min(self.window as u64) as usize;
        if rest.len() >= window {
            return self.source.read_at(at, rest);
        }
        let Held { at: held_at, bytes } = &mut *held;
        // What is held is wrong until all of the window is read.
        *held_at = u64::MAX;
        bytes.resize(window, 0);
        self.source.read_at(at, bytes)?;
        *held_at = at;
        rest.copy_from_slice(&bytes[..rest.len()]);
        Ok(())
    }

    fn len(&self) -> u64 {
        self.source.len()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    struct Counted(Vec<u8>, AtomicUsize);

    impl ReadAt for Counted {
        fn read_at(&self, offset: u64, out: &mut [u8]) -> io::Result<()> {
            self.1.fetch_add(1, Ordering::Relaxed);
            self.0.read_at(offset, out)
        }

        fn len(&self) -> u64 {
            self.0.len() as u64
        }
    }

    #[test]
    fn what_a_window_holds_is_not_read_again() {
        let source = Counted((0..200).collect(), AtomicUsize::new(0));
        let ahead = Ahead::new(&source, 32);
        let read = |at: u64, len: usize| {
            let mut out = vec![0; len];
            let before = source.1.load(Ordering::Relaxed);
            let read = ahead.read_at(at, &mut out).map(|()| out);
            if let Ok(out) = &read {
                assert_eq!(out[..], source.0[at as usize..][..len], "{at}, {len}");
            }
            (read.is_ok(), source.1.load(Ordering::Relaxed) - before)
        };
        let steps = [(0, 4), (4, 28), (30, 10), (60, 4), (62, 60), (62, 2), (20, 1), (190, 10), (195, 5), (199, 0)];
        assert_eq!(steps.map(|(at, len)| read(at, len)), [1, 0, 1, 0, 1, 0, 1, 1, 1, 0].map(|calls| (true, calls)));
        assert_eq!([(198, 3), (u64::MAX, 2)].map(|(at, len)| read(at, len).0), [false; 2]);
        assert!(read(0, 200).0);
    }
}
