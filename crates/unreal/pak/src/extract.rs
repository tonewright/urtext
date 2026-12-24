// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::entry::zone;
use crate::{Entry, Pak};
use read_at::ReadAt;
use urtext_cursor::Refused;

/// What reads a pak's entries, keeping its buffers and its Kraken decoder from one entry to the next: one a worker.
#[derive(Default)]
pub struct Extractor {
    stored: Vec<u8>,
    block: Vec<u8>,
    kraken: kraken::Decoder,
}

impl Extractor {
    /// `entry`'s bytes, of `pak` read from `source`, into `out`: its stored bytes read in one call, decrypted where
    /// they are encrypted and decompressed block by block.
    pub fn read(&mut self, pak: &Pak, source: &dyn ReadAt, entry: &Entry, out: &mut Vec<u8>) -> Result<(), Refused> {
        self.read_range(pak, source, entry, 0, entry.size, out)
    }

    /// The `len` bytes of `entry` from `from`, into `out`: only the blocks that hold them are read and decoded, so a
    /// shader of a library of gigabytes costs a few blocks.
    pub fn read_range(&mut self, pak: &Pak, source: &dyn ReadAt, entry: &Entry, from: u64, len: u64, out: &mut Vec<u8>) -> Result<(), Refused> {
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
                self.stored.resize((stop - first) as usize, 0);
                source.read_at(entry.data + first, &mut self.stored)?;
                key()?.decrypt(&mut self.stored);
                let shown = end.min(stop);
                out[..(shown - from) as usize].copy_from_slice(&self.stored[(from - first) as usize..(shown - first) as usize]);
            }
            let plain = from.max(decrypt);
            if plain < end {
                source.read_at(entry.data + plain, &mut out[(plain - from) as usize..])?;
            }
            return Ok(());
        }
        let method = pak.method(entry.method);
        if !method.eq_ignore_ascii_case("oodle") {
            return Err(Refused::Compression(method.to_string()));
        }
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
        out.clear();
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
        if len > kraken::most(end - begin) {
            return Err(Refused::Corrupt);
        }
        room(out, len)?;
        self.stored.resize((end - begin) as usize, 0);
        source.read_at(begin, &mut self.stored)?;
        for (n, &(at, _, decrypt, stored)) in (first..).zip(&runs) {
            let at = at.checked_sub(begin).ok_or(Refused::Layout("a block"))? as usize;
            if decrypt > 0 {
                key()?.decrypt(self.stored.get_mut(at..at + decrypt as usize).ok_or(Refused::Layout("a block"))?);
            }
            let packed = self.stored.get(at..at + stored as usize).ok_or(Refused::Layout("a block"))?;
            let (start, stop) = (n as u64 * block, ((n as u64 + 1) * block).min(entry.size));
            if stop - start > kraken::most(stored) {
                return Err(Refused::Corrupt);
            }
            let (wanted_from, wanted_to) = (start.max(from), stop.min(from + len));
            let whole = (wanted_from, wanted_to) == (start, stop);
            let target = match whole {
                true => {
                    out.resize((stop - from) as usize, 0);
                    &mut out[(start - from) as usize..]
                }
                false => {
                    room(&mut self.block, stop - start)?;
                    self.block.resize((stop - start) as usize, 0);
                    &mut self.block[..]
                }
            };
            let made = self.kraken.decode(packed, target).map_err(|_| Refused::Corrupt)?;
            if made != target.len() {
                return Err(Refused::Corrupt);
            }
            if !whole {
                let part = &self.block[(wanted_from - start) as usize..(wanted_to - start) as usize];
                out.extend_from_slice(part);
            }
        }
        Ok(())
    }
}

// A block's size is the file's word until it decodes, so its room is asked for, never taken, and filled block by block.
fn room(out: &mut Vec<u8>, len: u64) -> Result<(), Refused> {
    out.clear();
    out.try_reserve_exact(len as usize).map_err(|_| Refused::Layout("a block's size"))
}
