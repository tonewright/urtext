// SPDX-FileCopyrightText: the authors of CUE4Parse
// SPDX-FileCopyrightText: 2026 stringwright, changed
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt;

use crate::footer::{Method, SHA1};
use crate::{Pak, PakDepartures};
use urtext_cursor::{Cursor, Refused};
use urtext_index::CIPHER_BLOCK;

// What the engine writes before a file's bytes: its offset, two sizes, the codec, a hash, the flags and the size of a block.
const HEADER: u64 = 8 * 3 + 4 + SHA1 as u64 + 1 + 4;
// What follows it in a packed file: a count, and where each block begins and ends.
const COUNT: u64 = 4;
const BLOCK: u64 = 8 + 8;
const DELETED: u8 = 2;
// An encoded entry's first word: bits 0 to 5 are the size of a block, 6 to 21 how many there are, 22 whether they are
// encrypted, 23 to 28 the codec, and 29 to 31 whether the packed size, the size and the offset take four bytes, not eight.
const BLOCK_SIZE: u32 = 0x3f;
// A block's size is in units of 2 KB. If all its bits are set, it follows in a word of its own instead.
const BLOCK_UNIT: u32 = 11;

/// A file of a [`Pak`]: where its bytes lie and how they are stored, not the bytes. An [`Extractor`](crate::Extractor) reads
/// those.
#[derive(Clone)]
pub struct Entry<'p> {
    pub(crate) pak: &'p Pak,
    pub(crate) stored: Stored,
}

impl fmt::Debug for Entry<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Entry").field("size", &self.stored.size).finish_non_exhaustive()
    }
}

impl Entry<'_> {
    /// The file's size in bytes, uncompressed and decrypted.
    pub fn size(&self) -> u64 {
        self.stored.size
    }
}

#[derive(Clone)]
pub(crate) struct Stored {
    pub(crate) data: u64,
    pub(crate) size: u64,
    pub(crate) method: u32,
    pub(crate) encrypted: bool,
    pub(crate) encrypted_prefix: u64,
    pub(crate) block_size: u64,
    pub(crate) blocks: Vec<(u64, u64)>,
}

// What an encoded entry states before its blocks.
struct Head {
    bits: u32,
    encrypted_prefix: u64,
    block_size: u64,
    offset: u64,
    size: u64,
}

impl Head {
    fn read(c: &mut Cursor, departures: &PakDepartures) -> Result<Head, Refused> {
        let mut bits = c.u32()?;
        let mut encrypted_prefix = u64::MAX;
        if departures.bits_reordered {
            // Moves the bits to the places above. This order was found by CUE4Parse (Apache-2.0, `LICENSE-APACHE`).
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
                1 => 2 << 20,
                2 => 2 << 10,
                4 => 0,
                _ => return Err(Refused::Malformed("an entry's encrypted part")),
            };
        }
        let block_size = match bits & BLOCK_SIZE {
            BLOCK_SIZE => c.u32()? as u64,
            size => (size as u64) << BLOCK_UNIT,
        };
        let (first, second) = (Head::sized(c, bits, 31)?, Head::sized(c, bits, 30)?);
        let (offset, size) = if departures.size_first { (second, first) } else { (first, second) };
        Ok(Head { bits, encrypted_prefix, block_size, offset, size })
    }

    fn sized(c: &mut Cursor, bits: u32, bit: u32) -> Result<u64, Refused> {
        if bits & 1 << bit != 0 { c.u32().map(u64::from) } else { c.u64() }
    }
}

impl Stored {
    // Where an encoded entry's file lies, to put files in the order of their places without reading all their blocks.
    pub(crate) fn encoded_place(c: &mut Cursor, departures: &PakDepartures) -> Result<u64, Refused> {
        Head::read(c, departures).map(|head| head.offset)
    }

    pub(crate) fn encoded(c: &mut Cursor, departures: &PakDepartures) -> Result<Stored, Refused> {
        let Head { bits, encrypted_prefix, block_size, offset, size } = Head::read(c, departures)?;
        let method = (bits >> 23) & 0x3f;
        let compressed = if method == 0 { size } else { Head::sized(c, bits, 29)? };
        let encrypted = bits & 1 << 22 != 0;
        let count = ((bits >> 6) & 0xffff) as u64;
        let data = offset.checked_add(HEADER + if method == 0 { 0 } else { COUNT + BLOCK * count }).ok_or(Refused::Malformed("an entry's place"))?;
        let mut blocks = Vec::with_capacity(count as usize);
        if count == 1 && !encrypted {
            blocks.push((data, compressed));
        } else {
            let mut at = data;
            for _ in 0..count {
                let len = c.u32()? as u64;
                blocks.push((at, len));
                at = at.checked_add(if encrypted { len.next_multiple_of(CIPHER_BLOCK) } else { len }).ok_or(Refused::Malformed("a block"))?;
            }
        }
        let block_size = if count == 1 { size } else { block_size };
        Ok(Stored { data, size, method, encrypted, encrypted_prefix, block_size, blocks })
    }

    pub(crate) fn passed(c: &mut Cursor, written: Method) -> Result<bool, Refused> {
        c.skip(8 * 3)?;
        if written.read(c)? != 0 {
            c.skip(SHA1)?;
            c.list(BLOCK as usize)?;
        } else {
            c.skip(SHA1)?;
        }
        let flags = c.u8()?;
        c.skip(4)?;
        Ok(flags & DELETED != 0)
    }

    pub(crate) fn record(c: &mut Cursor, written: Method) -> Result<Stored, Refused> {
        let (offset, _, size, method) = (c.u64()?, c.u64()?, c.u64()?, written.read(c)?);
        c.skip(SHA1)?;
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
        let data = offset.checked_add(HEADER - written.short() + if method == 0 { 0 } else { COUNT + BLOCK * blocks.len() as u64 }).ok_or(Refused::Malformed("an entry's place"))?;
        Ok(Stored { data, size, method, encrypted, encrypted_prefix: u64::MAX, block_size, blocks })
    }
}

// The bytes that a run takes in the file, and how many of its first are encrypted.
pub(crate) struct Zone {
    pub(crate) taken: u64,
    pub(crate) encrypted: u64,
}

impl Zone {
    // Of a run of `stored` bytes, when `left` of the entry's are still encrypted.
    //
    // As in CUE4Parse's reader (Apache-2.0, `LICENSE-APACHE`). If only an entry's first bytes are encrypted, a run wholly
    // inside them is stored padded to 16 bytes. The run in which they end is not padded, and its tail is plain.
    pub(crate) fn of(left: &mut u64, stored: u64, encrypted: bool) -> Result<Zone, Refused> {
        if !encrypted {
            return Ok(Zone { taken: stored, encrypted: 0 });
        }
        let padded = stored.checked_next_multiple_of(CIPHER_BLOCK).ok_or(Refused::Malformed("a block"))?;
        let zone = if *left > stored { Zone { taken: padded, encrypted: padded } } else { Zone { taken: stored, encrypted: *left } };
        *left = left.saturating_sub(padded);
        Ok(zone)
    }
}
