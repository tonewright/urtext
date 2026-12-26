// SPDX-FileCopyrightText: the authors of CUE4Parse
// SPDX-FileCopyrightText: 2026 stringwright, changed
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::footer::Method;
use crate::PakDepartures;
use urtext_cursor::{Cursor, Refused};

const HEADER: u64 = 8 * 3 + 4 + 20 + 1 + 4;
const DELETED: u8 = 2;
const COMPRESSION_SIZE: u32 = 0x3f;

/// The place of a file's bytes in its pak, and how they are stored.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub(crate) data: u64,
    pub(crate) size: u64,
    pub(crate) method: u32,
    pub(crate) encrypted: bool,
    pub(crate) encrypted_prefix: u64,
    pub(crate) block_size: u64,
    pub(crate) blocks: Vec<(u64, u64)>,
}

impl Entry {
    /// The file's size in bytes, uncompressed and decrypted.
    pub fn size(&self) -> u64 {
        self.size
    }

    /// The offset in the pak of the file's stored bytes.
    pub fn data(&self) -> u64 {
        self.data
    }

    pub(crate) fn encoded(c: &mut Cursor, departures: &PakDepartures) -> Result<Entry, Refused> {
        let mut bits = c.u32()?;
        let mut encrypted_prefix = u64::MAX;
        if departures.bits_reordered {
            // This order was found by CUE4Parse (Apache-2.0, `LICENSE-APACHE`).
            bits = (bits >> 16) & 0x3f
                | (bits & 0xffff) << 6
                | (bits & 1 << 28) >> 6
                | (bits & 0x0fc0_0000) << 1
                | (bits & 0xc000_0000) >> 1
                | (bits & 1 << 29) << 2;
        }
        if departures.partly_encrypted {
            encrypted_prefix = match c.u8()? {
                0 => u64::MAX,
                1 => 0x20_0000,
                2 => 0x800,
                4 => 0,
                _ => return Err(Refused::Malformed("an entry's encrypted part")),
            };
        }
        let block_size = match bits & COMPRESSION_SIZE {
            COMPRESSION_SIZE => c.u32()? as u64,
            size => (size as u64) << 11,
        };
        let mut sized = |bit: u32| if bits & 1 << bit != 0 { c.u32().map(u64::from) } else { c.u64() };
        let (first, second) = (sized(31)?, sized(30)?);
        let (offset, size) = if departures.size_first { (second, first) } else { (first, second) };
        let method = (bits >> 23) & 0x3f;
        let compressed = if method == 0 { size } else { sized(29)? };
        let encrypted = bits & 1 << 22 != 0;
        let count = ((bits >> 6) & 0xffff) as u64;
        let data = offset.checked_add(HEADER + if method == 0 { 0 } else { 4 + 16 * count }).ok_or(Refused::Malformed("an entry's place"))?;
        let mut blocks = Vec::with_capacity(count as usize);
        if count == 1 && !encrypted {
            blocks.push((data, compressed));
        } else {
            let mut at = data;
            for _ in 0..count {
                let len = c.u32()? as u64;
                blocks.push((at, len));
                at = at.checked_add(if encrypted { len.next_multiple_of(16) } else { len }).ok_or(Refused::Malformed("a block"))?;
            }
        }
        let block_size = if count == 1 { size } else { block_size };
        Ok(Entry { data, size, method, encrypted, encrypted_prefix, block_size, blocks })
    }

    pub(crate) fn passed(c: &mut Cursor, written: Method) -> Result<bool, Refused> {
        c.skip(8 * 3)?;
        if written.read(c)? != 0 {
            c.skip(20)?;
            c.list(16)?;
        } else {
            c.skip(20)?;
        }
        let flags = c.u8()?;
        c.skip(4)?;
        Ok(flags & DELETED != 0)
    }

    pub(crate) fn record(c: &mut Cursor, written: Method) -> Result<Entry, Refused> {
        let (offset, _, size, method) = (c.u64()?, c.u64()?, c.u64()?, written.read(c)?);
        c.skip(20)?;
        let mut blocks = Vec::new();
        if method != 0 {
            for _ in 0..c.count()? {
                let (start, end) = (c.u64()?, c.u64()?);
                let at = offset.checked_add(start).ok_or(Refused::Malformed("a block"))?;
                blocks.push((at, end.checked_sub(start).ok_or(Refused::Malformed("a block"))?));
            }
        }
        let encrypted = c.u8()? & 1 != 0;
        let block_size = c.u32()? as u64;
        let data = offset.checked_add(HEADER - written.short() + if method == 0 { 0 } else { 4 + 16 * blocks.len() as u64 }).ok_or(Refused::Malformed("an entry's place"))?;
        Ok(Entry { data, size, method, encrypted, encrypted_prefix: u64::MAX, block_size, blocks })
    }
}

// As in CUE4Parse's reader (Apache-2.0, `LICENSE-APACHE`). If only an entry's first bytes are encrypted, a run wholly
// inside them is stored padded to 16 bytes. The run in which they end is not padded, and its tail is plain.
pub(crate) fn zone(left: &mut u64, stored: u64, encrypted: bool) -> Result<(u64, u64), Refused> {
    if !encrypted {
        return Ok((stored, 0));
    }
    let padded = stored.checked_next_multiple_of(16).ok_or(Refused::Malformed("a block"))?;
    let taken = if *left > stored { (padded, padded) } else { (stored, *left) };
    *left = left.saturating_sub(padded);
    Ok(taken)
}
