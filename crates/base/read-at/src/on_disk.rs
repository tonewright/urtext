// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt;
use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crate::ReadAt;

/// A file on disk, which must not change while this exists. Threads that read at the same time each get a handle of
/// their own, because Windows makes threads that share one wait for each other.
pub struct OnDisk {
    path: Arc<Path>,
    len: u64,
    handles: Arc<Handles>,
}

/// Open files that are kept between reads, for the [`OnDisk`]s that share them. Only those used last are kept, as a game can
/// have more files than a system lets a program open. They close when this and all of those are dropped.
pub struct Handles {
    most: usize,
    // Each with the path of its file, the latest at the end.
    idle: Mutex<Vec<(Arc<Path>, File)>>,
}

impl fmt::Debug for OnDisk {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OnDisk").field("path", &self.path).field("len", &self.len).finish_non_exhaustive()
    }
}

impl fmt::Debug for Handles {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Handles").field("most", &self.most).field("idle", &self.idle().len()).finish_non_exhaustive()
    }
}

impl OnDisk {
    /// Opens the file at `path`. It stays open.
    pub fn open(path: &Path) -> io::Result<OnDisk> {
        let file = File::open(path)?;
        let (path, len, handles) = (Arc::<Path>::from(path), file.metadata()?.len(), Handles::at_most(usize::MAX));
        handles.put(&path, file);
        Ok(OnDisk { path, len, handles })
    }

    /// Returns the file at `path`, of `len` bytes, without opening it. A read opens it and leaves it open in `handles`, where only
    /// this `OnDisk` finds it again, so keep it for the next read. Give all files of a game the same `handles`.
    pub fn closed(path: PathBuf, len: u64, handles: &Arc<Handles>) -> OnDisk {
        OnDisk { path: path.into(), len, handles: handles.clone() }
    }
}

impl Handles {
    /// Keeps at most `most` handles open between reads. Opening a file anew for each read can take longer than the read, and two
    /// or more for each thread save most of that. With 0, each read opens its file and closes it, and none stays open between reads.
    pub fn at_most(most: usize) -> Arc<Handles> {
        Arc::new(Handles { most, idle: Mutex::default() })
    }

    fn take(&self, path: &Arc<Path>) -> Option<File> {
        let mut idle = self.idle();
        let n = idle.iter().rposition(|(of, _)| Arc::ptr_eq(of, path))?;
        Some(idle.remove(n).1)
    }

    fn put(&self, path: &Arc<Path>, file: File) {
        let mut idle = self.idle();
        idle.push((path.clone(), file));
        // Closing one takes a while, so that others must not wait for it.
        let oldest = (idle.len() > self.most).then(|| idle.remove(0));
        drop(idle);
        drop(oldest);
    }

    fn idle(&self) -> MutexGuard<'_, Vec<(Arc<Path>, File)>> {
        self.idle.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl ReadAt for OnDisk {
    fn read_at(&self, offset: u64, out: &mut [u8]) -> io::Result<()> {
        if offset.checked_add(out.len() as u64).is_none_or(|end| end > self.len) {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        let file = match self.handles.take(&self.path) {
            Some(file) => file,
            None => File::open(&self.path)?,
        };
        fill(&file, offset, out)?;
        self.handles.put(&self.path, file);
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
        let [none, few] = [0, 2].map(|most| OnDisk::closed(at.clone(), bytes.len() as u64, &Handles::at_most(most)));
        let sources: [&dyn ReadAt; 4] = [&bytes, &disk, &none, &few];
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
    #[test]
    fn files_share_the_handles_that_were_used_last() {
        let at = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
        let handles = Handles::at_most(2);
        let files = [(); 3].map(|()| OnDisk::closed(at.clone(), 16, &handles));
        let open = || [0, 1, 2].map(|n| handles.idle().iter().filter(|(of, _)| Arc::ptr_eq(of, &files[n].path)).count());
        let mut seen = vec![open()];
        for n in [0, 0, 1, 0, 2] {
            files[n].read_at(0, &mut [0; 16]).unwrap();
            seen.push(open());
        }
        assert_eq!(seen, [[0, 0, 0], [1, 0, 0], [1, 0, 0], [1, 1, 0], [1, 1, 0], [1, 0, 1]]);
    }
}
