// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Bytes read at any offset, by several threads at once: what a reader of a large file asks of whoever opened it.

#![warn(missing_debug_implementations)]

use std::fmt;
use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

/// Bytes that lie somewhere, read a range at a time by several threads at once.
pub trait ReadAt: Send + Sync {
    /// Fills `out` from `offset`: all of it, or an error.
    fn read_at(&self, offset: u64, out: &mut [u8]) -> io::Result<()>;

    /// How many bytes there are.
    fn len(&self) -> u64;

    /// Whether there are none.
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

/// A file on disk, for a caller with no source of its own. It opens the file again for each thread reading at once, as
/// Windows makes the readers of one handle wait for each other; the file must stay as it is while this is held.
pub struct OnDisk {
    path: PathBuf,
    len: u64,
    idle: Mutex<Vec<File>>,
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
        Ok(OnDisk { path: path.to_path_buf(), len: file.metadata()?.len(), idle: Mutex::new(vec![file]) })
    }
}

impl ReadAt for OnDisk {
    fn read_at(&self, offset: u64, out: &mut [u8]) -> io::Result<()> {
        if offset.checked_add(out.len() as u64).is_none_or(|end| end > self.len) {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        let idle = self.idle.lock().unwrap_or_else(PoisonError::into_inner).pop();
        let file = match idle {
            Some(file) => file,
            None => File::open(&self.path)?,
        };
        fill(&file, offset, out)?;
        self.idle.lock().unwrap_or_else(PoisonError::into_inner).push(file);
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
        let sources: [&dyn ReadAt; 2] = [&bytes, &disk];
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
