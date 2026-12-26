// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt;
use crate::entry::zone;
use crate::{Entry, Pak};
use read_at::ReadAt;
use urtext_blocks::{room, Blocks};
use urtext_cursor::Refused;

/// What reads a pak's entries, keeping its buffers and its decoders from one entry to the next: one a worker.
#[derive(Default)]
pub struct Extractor {
    stored: Vec<u8>,
    blocks: Blocks,
}

impl fmt::Debug for Extractor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Extractor").finish_non_exhaustive()
    }
}

impl Extractor {
    /// `entry`'s bytes, of `pak` read from `source`, into `out`: its stored bytes read in one call, decrypted where
    /// they are encrypted and decompressed block by block.
    pub fn read(&mut self, pak: &Pak, source: &dyn ReadAt, entry: &Entry, out: &mut Vec<u8>) -> Result<(), Refused> {
        self.read_range(pak, source, entry, 0, entry.size, out)
    }

    /// The `len` bytes of `entry` from `from`, into `out`: only the blocks that hold them are read and decoded, so a
    /// shader of a library of gigabytes costs a few blocks.
    /// `out` is left empty where it is refused.
    pub fn read_range(&mut self, pak: &Pak, source: &dyn ReadAt, entry: &Entry, from: u64, len: u64, out: &mut Vec<u8>) -> Result<(), Refused> {
        let made = self.fill(pak, source, entry, from, len, out);
        out.truncate(if made.is_ok() { len as usize } else { 0 });
        made
    }

    fn fill(&mut self, pak: &Pak, source: &dyn ReadAt, entry: &Entry, from: u64, len: u64, out: &mut Vec<u8>) -> Result<(), Refused> {
        if from.checked_add(len).is_none_or(|end| end > entry.size) {
            return Err(Refused::Short);
        }
        let key = || pak.key.as_ref().ok_or(Refused::NoKey(pak.guid));
        let mut left = entry.encrypted_prefix;
        if entry.method == 0 {
            let (read, decrypt) = zone(&mut left, entry.size, entry.encrypted)?;
            if entry.data.checked_add(read).is_none_or(|end| end > source.len()) {
                return Err(Refused::Short);
            }
            let end = from + len;
            out.resize(len as usize, 0);
            if from < decrypt {
                let (first, stop) = (from / 16 * 16, end.next_multiple_of(16).min(decrypt));
                room(&mut self.stored, (stop - first) as usize)?;
                let stored = &mut self.stored[..(stop - first) as usize];
                source.read_at(entry.data + first, stored)?;
                key()?.decrypt(stored);
                let shown = end.min(stop);
                out[..(shown - from) as usize].copy_from_slice(&self.stored[(from - first) as usize..(shown - first) as usize]);
            }
            let plain = from.max(decrypt);
            if plain < end {
                source.read_at(entry.data + plain, &mut out[(plain - from) as usize..])?;
            }
            return Ok(());
        }
        let codec = pak.methods.get(entry.method)?;
        if entry.blocks.is_empty() {
            return Err(Refused::Layout("an entry with no blocks"));
        }
        if entry.block_size > u32::MAX as u64 {
            return Err(Refused::Layout("a block's size"));
        }
        let block = entry.block_size.max(1);
        if entry.size > block * entry.blocks.len() as u64 {
            return Err(Refused::Short);
        }
        if len == 0 {
            return Ok(());
        }
        let (first, last) = ((from / block) as usize, ((from + len - 1) / block) as usize);
        let mut runs = Vec::with_capacity(last + 1 - first);
        for (n, &(at, stored)) in entry.blocks.iter().enumerate().take(last + 1) {
            let (read, decrypt) = zone(&mut left, stored, entry.encrypted)?;
            if n >= first {
                runs.push((at, read, decrypt, stored));
            }
        }
        let (begin, end) = (runs[0].0, runs[runs.len() - 1].0.saturating_add(runs[runs.len() - 1].1));
        if end.checked_sub(begin).is_none_or(|n| begin.checked_add(n).is_none_or(|stop| stop > source.len())) {
            return Err(Refused::Short);
        }
        if len > codec.most(end - begin) {
            return Err(Refused::Corrupt);
        }
        out.try_reserve_exact((len as usize).saturating_sub(out.len())).map_err(|_| Refused::Layout("a block's size"))?;
        let mut made = 0;
        room(&mut self.stored, (end - begin) as usize)?;
        let held = &mut self.stored[..(end - begin) as usize];
        source.read_at(begin, held)?;
        for (n, &(at, _, decrypt, stored)) in (first..).zip(&runs) {
            let at = at.checked_sub(begin).ok_or(Refused::Layout("a block"))? as usize;
            if decrypt > 0 {
                key()?.decrypt(held.get_mut(at..at + decrypt as usize).ok_or(Refused::Layout("a block"))?);
            }
            let packed = held.get(at..at + stored as usize).ok_or(Refused::Layout("a block"))?;
            let (start, stop) = (n as u64 * block, ((n as u64 + 1) * block).min(entry.size));
            made = self.blocks.put(codec, packed, stop - start, start.max(from) - start..stop.min(from + len) - start, out, made)?;
        }
        Ok(())
    }
}
