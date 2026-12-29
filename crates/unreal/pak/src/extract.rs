// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt;
use std::ops::Range;

use read_at::ReadAt;
use urtext_blocks::Blocks;
use urtext_cursor::{reserve, room, Refused};
use urtext_index::{Key, CIPHER_BLOCK};

use crate::entry::Zone;
use crate::Entry;

const BLOCK: Refused = Refused::Malformed("a block");

// A stored block: its offset in the pak, its size without padding, and what of it is encrypted.
struct Run {
    at: u64,
    len: u64,
    zone: Zone,
}

/// Reads the entries of a pak. Keep one per thread, as it reuses its buffers and decoders.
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
    /// Reads the whole of `entry` into `out`, replacing its content. `source` holds the entry's pak.
    pub fn read(&mut self, source: &dyn ReadAt, entry: &Entry, out: &mut Vec<u8>) -> Result<(), Refused> {
        self.read_range(source, entry, 0, entry.size(), out)
    }

    /// Reads `len` bytes of `entry` from offset `from` into `out`, replacing its content. Only the blocks that hold
    /// them are read and decoded. `out` is left empty if this fails.
    ///
    /// Fails with [`Refused::Unsupported`] for an encrypted file of a pak whose index is not encrypted, as nothing then tells
    /// which key is right.
    pub fn read_range(&mut self, source: &dyn ReadAt, entry: &Entry, from: u64, len: u64, out: &mut Vec<u8>) -> Result<(), Refused> {
        let made = match from.checked_add(len).is_some_and(|end| end <= entry.size()) {
            true if entry.stored.method == 0 => self.plain(source, entry, from..from + len, out),
            true => self.packed(source, entry, from..from + len, out),
            false => Err(Refused::Short),
        };
        out.truncate(if made.is_ok() { len as usize } else { 0 });
        made
    }

    // Reads bytes that are stored as they are, but may be encrypted.
    fn plain(&mut self, source: &dyn ReadAt, entry: &Entry, asked: Range<u64>, out: &mut Vec<u8>) -> Result<(), Refused> {
        let stored = &entry.stored;
        let zone = Zone::of(&mut stored.encrypted_prefix.clone(), stored.size, stored.encrypted)?;
        if stored.data.checked_add(zone.taken).is_none_or(|end| end > source.len()) {
            return Err(Refused::Short);
        }
        room(out, (asked.end - asked.start) as usize)?;
        if asked.start < zone.encrypted {
            let first = asked.start / CIPHER_BLOCK * CIPHER_BLOCK;
            let stop = asked.end.next_multiple_of(CIPHER_BLOCK).min(zone.encrypted);
            let len = (stop - first) as usize;
            room(&mut self.stored, len)?;
            let held = &mut self.stored[..len];
            source.read_at(stored.data + first, held)?;
            key(entry)?.decrypt(held);
            let shown = asked.end.min(stop);
            out[..(shown - asked.start) as usize].copy_from_slice(&held[(asked.start - first) as usize..(shown - first) as usize]);
        }
        let plain = asked.start.max(zone.encrypted);
        if plain < asked.end {
            source.read_at(stored.data + plain, &mut out[(plain - asked.start) as usize..(asked.end - asked.start) as usize])?;
        }
        Ok(())
    }

    fn packed(&mut self, source: &dyn ReadAt, entry: &Entry, asked: Range<u64>, out: &mut Vec<u8>) -> Result<(), Refused> {
        let (stored, len) = (&entry.stored, asked.end - asked.start);
        let codec = entry.pak.methods.get(stored.method)?;
        if stored.blocks.is_empty() {
            return Err(Refused::Malformed("an entry with no blocks"));
        }
        if stored.block_size > u32::MAX as u64 {
            return Err(Refused::Malformed("a block's size"));
        }
        let block = stored.block_size.max(1);
        if stored.size > block * stored.blocks.len() as u64 {
            return Err(Refused::Short);
        }
        if len == 0 {
            return Ok(());
        }
        let (first, last) = ((asked.start / block) as usize, ((asked.end - 1) / block) as usize);
        // Every block up to the last asked for, as what those before it leave encrypted decides how it is stored.
        let (mut left, mut runs) = (stored.encrypted_prefix, Vec::with_capacity(last + 1 - first));
        for (n, &(at, len)) in stored.blocks.iter().enumerate().take(last + 1) {
            let zone = Zone::of(&mut left, len, stored.encrypted)?;
            if n >= first {
                runs.push(Run { at, len, zone });
            }
        }
        let (begin, end) = (runs[0].at, runs[runs.len() - 1].at.saturating_add(runs[runs.len() - 1].zone.taken));
        if end.checked_sub(begin).is_none_or(|_| end > source.len()) {
            return Err(Refused::Short);
        }
        if len > codec.most(end - begin) {
            return Err(Refused::Corrupt);
        }
        reserve(out, len as usize)?;
        room(&mut self.stored, (end - begin) as usize)?;
        let held = &mut self.stored[..(end - begin) as usize];
        source.read_at(begin, held)?;
        let mut made = 0;
        for (n, Run { at, len, zone }) in (first..).zip(&runs) {
            let at = at.checked_sub(begin).ok_or(BLOCK)? as usize;
            if zone.encrypted > 0 {
                key(entry)?.decrypt(held.get_mut(at..at + zone.encrypted as usize).ok_or(BLOCK)?);
            }
            let packed = held.get(at..at + *len as usize).ok_or(BLOCK)?;
            let (start, stop) = (n as u64 * block, ((n as u64 + 1) * block).min(stored.size));
            made = self.blocks.put(codec, packed, stop - start, start.max(asked.start) - start..stop.min(asked.end) - start, out, made)?;
        }
        Ok(())
    }
}

fn key<'p>(entry: &Entry<'p>) -> Result<&'p Key, Refused> {
    entry.pak.key.as_ref().ok_or(Refused::unsupported("an encrypted file of a pak whose index is not"))
}
