// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::ops::Range;

use read_at::ReadAt;
use urtext_index::{codec_names, Codecs};
use urtext_cursor::{Cursor, Refused};
use urtext_fields::{Guid, Fields};
use urtext_ids::Numbering;

const MAGIC: [u8; 16] = *b"-==--==--==--==-";
const HEADER: usize = 144;
const ID: usize = 12;
const EXTENT: usize = 10;
const BLOCK: usize = 12;
const DIRECTORY_INDEX: u8 = 2;
const PARTITION_SIZE: u8 = 3;
const PERFECT_HASH: u8 = 4;
const OVERFLOW: u8 = 5;
// A block states its codec in one byte.
const CODECS: u32 = 255;
const VERSIONS: std::ops::RangeInclusive<u8> = 1..=9;
const ENCRYPTED: u8 = 1 << 1;
const SIGNED: u8 = 1 << 2;
const INDEXED: u8 = 1 << 3;

pub(crate) struct Block {
    pub(crate) place: u64,
    pub(crate) stored: u64,
    pub(crate) size: u64,
    pub(crate) method: u32,
}

pub(crate) struct Table {
    pub(crate) id: u64,
    pub(crate) guid: Guid,
    pub(crate) encrypted: bool,
    pub(crate) codecs: Codecs,
    pub(crate) block_size: u64,
    pub(crate) partition_size: u64,
    pub(crate) partitions: u32,
    pub(crate) directory: Option<(u64, u64)>,
    version: u8,
    bytes: Vec<u8>,
    seeds: Range<usize>,
    blocks: Range<usize>,
    chunks: usize,
    // The chunks that the table's hash does not find, sorted by id: all of them before version 4, which has no hash.
    sorted: Vec<u32>,
}

impl Table {
    pub(crate) fn read(source: &dyn ReadAt) -> Result<Table, Refused> {
        let mut header = [0u8; HEADER];
        source.read_at(0, header.get_mut(..source.len().min(HEADER as u64) as usize).expect("no longer than itself"))?;
        let mut c = Cursor::new(&header);
        if c.take(16)? != MAGIC {
            return Err(if source.len() < 16 { Refused::Short } else { Refused::Magic });
        }
        if source.len() < HEADER as u64 {
            return Err(Refused::Short);
        }
        let version = c.u8()?;
        if !VERSIONS.contains(&version) {
            return Err(Refused::Version(version.into()));
        }
        c.skip(3)?;
        let (stated, chunks, blocks, block) = (c.u32()?, c.u32()?, c.u32()?, c.u32()?);
        if stated as usize != HEADER || block as usize != BLOCK {
            return Err(Refused::Malformed("a table's header"));
        }
        let (named, width, block_size, directory, partitions) = (c.u32()?, c.u32()?, c.u32()?, c.u32()?, c.u32()?);
        let (id, guid, flags) = (c.u64()?, c.guid()?, c.u8()?);
        c.skip(3)?;
        let (seeds, partition_size, loose) = (c.u32()?, c.u64()?, c.u32()?);
        let seeds = if version >= PERFECT_HASH { seeds } else { 0 };
        let loose = if version >= OVERFLOW { loose } else { 0 };
        let (partitions, partition_size) = if version >= PARTITION_SIZE { (partitions.max(1), partition_size) } else { (1, u64::MAX) };
        if partition_size == 0 || block_size == 0 && blocks > 0 || named > CODECS {
            return Err(Refused::Malformed("a table's header"));
        }

        let sizes = [(chunks, ID + EXTENT), (seeds, 4), (loose, 4), (blocks, BLOCK), (named, width as usize)].map(|(n, each)| u64::from(n).saturating_mul(each as u64));
        let held = sizes.iter().fold(0u64, |sum, size| sum.saturating_add(*size));
        let after = held.checked_add(HEADER as u64).filter(|&end| end <= source.len()).ok_or(Refused::Short)?;
        let mut bytes = vec![0; held as usize];
        source.read_at(HEADER as u64, &mut bytes)?;
        let mut at = 0;
        let [_, seeds, loose, blocks_at, named] = sizes.map(|size| {
            at += size as usize;
            at - size as usize..at
        });
        let codecs = Codecs::new(codec_names(&bytes[named.clone()], width as usize));
        let mut sorted: Vec<u32> = match seeds.is_empty() {
            true => (0..chunks).collect(),
            false => bytes[loose.clone()].as_chunks().0.iter().map(|n| u32::from_le_bytes(*n)).filter(|&n| n < chunks).collect(),
        };
        bytes.truncate(named.start);
        bytes.shrink_to_fit();

        let mut table = Table { id, guid, encrypted: flags & ENCRYPTED != 0, codecs, block_size: block_size.max(1).into(), partition_size, partitions, directory: None, version, bytes, seeds, blocks: blocks_at, chunks: chunks as usize, sorted: Vec::new() };
        sorted.sort_unstable_by_key(|&n| table.id(n as usize));
        table.sorted = sorted;
        if version >= DIRECTORY_INDEX && flags & INDEXED != 0 && directory > 0 {
            let signed = if flags & SIGNED != 0 { signatures(source, after, blocks)? } else { 0 };
            table.directory = Some((after + signed, directory.into()));
        }
        Ok(table)
    }

    pub(crate) fn len(&self) -> usize {
        self.chunks
    }

    pub(crate) fn numbering(&self) -> Numbering {
        if self.version >= OVERFLOW { Numbering::Five } else { Numbering::Four }
    }

    pub(crate) fn blocks(&self) -> u64 {
        (self.blocks.len() / BLOCK) as u64
    }

    fn array<const N: usize>(&self, at: usize) -> [u8; N] {
        *self.bytes[at..].first_chunk().expect("inside the table")
    }

    pub(crate) fn id(&self, chunk: usize) -> [u8; ID] {
        self.array(chunk * ID)
    }

    // A chunk's offset and size in the container's uncompressed data, each stored as five big-endian bytes.
    pub(crate) fn extent(&self, chunk: usize) -> (u64, u64) {
        let [a, b, c, d, e, f, g, h, i, j] = self.array::<EXTENT>(self.chunks * ID + chunk * EXTENT);
        (u64::from_be_bytes([0, 0, 0, a, b, c, d, e]), u64::from_be_bytes([0, 0, 0, f, g, h, i, j]))
    }

    pub(crate) fn block(&self, n: u64) -> Block {
        let [a, b, c, d, e, f, g, h, i, j, k, method] = self.array::<BLOCK>(self.blocks.start + n as usize * BLOCK);
        let three = |a, b, c| u64::from(u32::from_le_bytes([a, b, c, 0]));
        Block { place: u64::from_le_bytes([a, b, c, d, e, 0, 0, 0]), stored: three(f, g, h), size: three(i, j, k), method: method.into() }
    }

    pub(crate) fn find(&self, id: &[u8; ID]) -> Option<usize> {
        let sorted = || self.sorted.binary_search_by_key(id, |&n| self.id(n as usize)).ok().map(|at| self.sorted[at] as usize);
        if self.seeds.is_empty() || self.chunks == 0 {
            return sorted();
        }
        let seed = i32::from_le_bytes(self.array(self.seeds.start + (hashed(id, 0) % (self.seeds.len() / 4) as u64) as usize * 4));
        let held = |&n: &usize| n < self.chunks && self.id(n) == *id;
        match seed {
            0 => None,
            1.. => Some((hashed(id, seed as u64) % self.chunks as u64) as usize).filter(held),
            _ => match seed.unsigned_abs() as usize - 1 {
                slot if slot < self.chunks => Some(slot).filter(held),
                _ => sorted(),
            },
        }
    }
}

fn signatures(source: &dyn ReadAt, at: u64, blocks: u32) -> Result<u64, Refused> {
    let mut len = [0; 4];
    if at + 4 > source.len() {
        return Err(Refused::Short);
    }
    source.read_at(at, &mut len)?;
    let len = u64::from(u32::from_le_bytes(len));
    // The length, two signatures of it, and a SHA-1 of each block.
    Ok(4 + 2 * len + 20 * u64::from(blocks))
}

const FNV_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

// The 64-bit FNV-1 hash.
fn hashed(id: &[u8; ID], seed: u64) -> u64 {
    let from = if seed == 0 { FNV_BASIS } else { seed };
    id.iter().fold(from, |hash, &byte| hash.wrapping_mul(FNV_PRIME) ^ u64::from(byte))
}
