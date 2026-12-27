// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! A source of bytes that several threads can read at any offset at once, as a reader of large files needs.

#![warn(missing_debug_implementations)]

mod ahead;

use std::fmt;
use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

pub use ahead::Ahead;

/// A source of bytes that several threads can read at any offset at once.
pub trait ReadAt: Send + Sync {
    /// Fills the whole of `out` with the bytes from `offset`, or fails.
    fn read_at(&self, offset: u64, out: &mut [u8]) -> io::Result<()>;

    /// The number of bytes.
    fn len(&self) -> u64;

    /// Whether there are no bytes.
    fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

impl ReadAt for [u8] {
    fn read_at(&self, offset: u64, out: &mut [u8]) -> io::Result<()> {
        let from = usize::try_from(offset).ok();
        let held = from.and_then(|from| self.get(from..from.checked_add(out.len())?)).ok_or(io::ErrorKind::UnexpectedEof)?;
        out.copy_from_slice(held);
        Ok(())
    }

    fn len(&self) -> u64 {
        <[u8]>::len(self) as u64
    }
}

impl ReadAt for Vec<u8> {
    fn read_at(&self, offset: u64, out: &mut [u8]) -> io::Result<()> {
        self.as_slice().read_at(offset, out)
    }

    fn len(&self) -> u64 {
        Vec::len(self) as u64
    }
}

impl<T: ReadAt + ?Sized> ReadAt for &T {
    fn read_at(&self, offset: u64, out: &mut [u8]) -> io::Result<()> {
        (**self).read_at(offset, out)
    }

    fn len(&self) -> u64 {
        (**self).len()
    }
}

impl<T: ReadAt + ?Sized> ReadAt for Box<T> {
    fn read_at(&self, offset: u64, out: &mut [u8]) -> io::Result<()> {
        (**self).read_at(offset, out)
    }

    fn len(&self) -> u64 {
        (**self).len()
    }
}

impl<T: ReadAt + ?Sized> ReadAt for Arc<T> {
    fn read_at(&self, offset: u64, out: &mut [u8]) -> io::Result<()> {
        (**self).read_at(offset, out)
    }

    fn len(&self) -> u64 {
        (**self).len()
    }
}

/// A file on disk, which must not change while this exists. Threads that read at the same time each get a handle of
/// their own, because Windows makes threads that share one wait for each other.
pub struct OnDisk {
    path: PathBuf,
    len: u64,
    // The handles that no thread is using, or `None` if none is kept.
    idle: Option<Mutex<Vec<File>>>,
}

impl fmt::Debug for OnDisk {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OnDisk").field("path", &self.path).field("len", &self.len).finish_non_exhaustive()
    }
}

impl OnDisk {
    /// Opens the file at `path`.
    pub fn open(path: &Path) -> io::Result<OnDisk> {
        let file = File::open(path)?;
        Ok(OnDisk { path: path.to_path_buf(), len: file.metadata()?.len(), idle: Some(Mutex::new(vec![file])) })
    }

    /// Returns the file at `path`, of `len` bytes, without opening it. It is opened for each read and closed after, so that
    /// a game of many thousand files does not hold more open than a system allows.
    pub fn closed(path: PathBuf, len: u64) -> OnDisk {
        OnDisk { path, len, idle: None }
    }

    fn idle(&self) -> Option<MutexGuard<'_, Vec<File>>> {
        self.idle.as_ref().map(|idle| idle.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

impl ReadAt for OnDisk {
    fn read_at(&self, offset: u64, out: &mut [u8]) -> io::Result<()> {
        if offset.checked_add(out.len() as u64).is_none_or(|end| end > self.len) {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        let idle = self.idle().and_then(|mut idle| idle.pop());
        let file = match idle {
            Some(file) => file,
            None => File::open(&self.path)?,
        };
        fill(&file, offset, out)?;
        if let Some(mut idle) = self.idle() {
            idle.push(file);
        }
        Ok(())
    }

    fn len(&self) -> u64 {
        self.len
    }
}

#[cfg(windows)]
fn fill(file: &File, mut offset: u64, mut out: &mut [u8]) -> io::Result<()> {
    use std::os::windows::fs::FileExt;
    while !out.is_empty() {
        match file.seek_read(out, offset) {
            Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
            Ok(n) => {
                out = &mut out[n..];
                offset += n as u64;
            }
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(error) => return Err(error),
        }
    }
    Ok(())
}

#[cfg(unix)]
fn fill(file: &File, offset: u64, out: &mut [u8]) -> io::Result<()> {
    std::os::unix::fs::FileExt::read_exact_at(file, out, offset)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_range_is_read_whole_or_refused_from_memory_and_from_disk_alike() {
        let at = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
        let bytes = std::fs::read(&at).unwrap();
        let disk = OnDisk::open(&at).unwrap();
        let closed = OnDisk::closed(at, bytes.len() as u64);
        let sources: [&dyn ReadAt; 3] = [&bytes, &disk, &closed];
        for source in sources {
            assert_eq!(source.len(), bytes.len() as u64);
            std::thread::scope(|threads| {
                for from in 0..8 {
                    let bytes = &bytes;
                    threads.spawn(move || {
                        let mut out = [0; 16];
                        source.read_at(from, &mut out).unwrap();
                        assert_eq!(out, bytes[from as usize..from as usize + 16]);
                    });
                }
            });
            for from in [bytes.len() as u64 - 15, u64::MAX - 1, u64::MAX] {
                assert!(source.read_at(from, &mut [0; 16]).is_err());
            }
        }
    }
}
