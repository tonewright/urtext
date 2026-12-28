// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt;
use read_at::ReadAt;
use urtext_blocks::{room, Blocks};
use urtext_cursor::Refused;
use urtext_index::CIPHER_BLOCK;

use crate::table::{Block, Table};
use crate::Chunk;

// The most bytes read in one call, and the most read and dropped between two blocks to read both in one call.
// 4 KB more cost less than another call, and 4 MB keep a thread's buffer small. Other sizes were not measured.
const BATCH: u64 = 4 << 20;
const GAP: u64 = 4 << 10;

/// Reads the chunks of a container. Keep one per thread, as it reuses its buffers and decoders.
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
    /// Reads the whole of `chunk` into `out`, replacing its content. `parts` are the container's `.ucas` files in
    /// order.
    pub fn read<S: ReadAt>(&mut self, parts: &[S], chunk: Chunk, out: &mut Vec<u8>) -> Result<(), Refused> {
        self.read_range(parts, chunk, 0, chunk.size(), out)
    }

    /// Reads `len` bytes of `chunk` from offset `from` into `out`, replacing its content. Only the blocks that hold
    /// them are read and decoded. `out` is left empty if this fails.
    pub fn read_range<S: ReadAt>(&mut self, parts: &[S], chunk: Chunk, from: u64, len: u64, out: &mut Vec<u8>) -> Result<(), Refused> {
        let made = self.fill(parts, chunk, from, len, out);
        out.truncate(if made.is_ok() { len as usize } else { 0 });
        made
    }

    fn fill<S: ReadAt>(&mut self, parts: &[S], chunk: Chunk, from: u64, len: u64, out: &mut Vec<u8>) -> Result<(), Refused> {
        let (table, start, size) = (&chunk.container.table, chunk.place(), chunk.size());
        if from.checked_add(len).is_none_or(|end| end > size) {
            return Err(Refused::Short);
        }
        if len == 0 {
            return Ok(());
        }
        let (start, end) = (start + from, start + from + len);
        let (first, last) = (start / table.block_size, (end - 1) / table.block_size);
        checked(table, parts, first, last, end)?;
        out.try_reserve_exact((len as usize).saturating_sub(out.len())).map_err(|_| Refused::Malformed("a chunk's size"))?;

        let (mut n, mut made) = (first, 0);
        while n <= last {
            let head = table.block(n);
            let part = head.place / table.partition_size;
            let source = &parts[part as usize];
            let at = head.place % table.partition_size;
            let (mut stop, mut until) = (n + 1, head.place + taken(table, &head));
            let mut plain = !table.encrypted && head.method == 0;
            while stop <= last {
                let next = table.block(stop);
                let ends = next.place + taken(table, &next);
                if next.place / table.partition_size != part || next.place - until > GAP || ends - head.place > BATCH {
                    break;
                }
                plain &= next.method == 0 && next.place - head.place == (stop - n) * table.block_size;
                (stop, until) = (stop + 1, ends);
            }
            let read = (until - head.place) as usize;
            let within = start.max(n * table.block_size)..end.min(stop * table.block_size);
            if plain {
                let end = made + (within.end - within.start) as usize;
                room(out, end)?;
                source.read_at(at + within.start - n * table.block_size, &mut out[made..end])?;
                (n, made) = (stop, end);
                continue;
            }
            room(&mut self.stored, read)?;
            source.read_at(at, &mut self.stored[..read])?;
            for (n, block) in (n..stop).map(|n| (n, table.block(n))) {
                let at = (block.place - head.place) as usize;
                if let Some(key) = &chunk.container.key {
                    key.decrypt(&mut self.stored[at..at + taken(table, &block) as usize]);
                }
                let packed = &self.stored[at..at + block.stored as usize];
                let base = n * table.block_size;
                let part = within.start.max(base) - base..within.end.min(base + table.block_size) - base;
                made = match block.method {
                    0 => {
                        let end = made + (part.end - part.start) as usize;
                        room(out, end)?;
                        out[made..end].copy_from_slice(&packed[part.start as usize..part.end as usize]);
                        end
                    }
                    method => self.blocks.put(table.codecs.get(method)?, packed, block.size, part, out, made)?,
                };
            }
            n = stop;
        }
        Ok(())
    }
}

fn taken(table: &Table, block: &Block) -> u64 {
    if table.encrypted { block.stored.next_multiple_of(CIPHER_BLOCK) } else { block.stored }
}

// Room for the whole range is made before the first block is read. So every block is checked first: it must decode to
// its part of the range, lie inside its file, and not overlap the block before it.
fn checked<S: ReadAt>(table: &Table, parts: &[S], first: u64, last: u64, end: u64) -> Result<(), Refused> {
    if last >= table.blocks() {
        return Err(Refused::Malformed("a chunk's place"));
    }
    let mut passed = 0;
    for n in first..=last {
        let block = table.block(n);
        let most = match block.method {
            0 => block.stored,
            method => table.codecs.get(method)?.most(block.stored),
        };
        if block.place < passed {
            return Err(Refused::Malformed("a block's place"));
        }
        let part = parts.get((block.place / table.partition_size) as usize).ok_or(Refused::Malformed("a container's part"))?;
        if block.place % table.partition_size + taken(table, &block) > part.len() {
            return Err(Refused::Short);
        }
        if block.size > most || block.size < (end - n * table.block_size).min(table.block_size) {
            return Err(Refused::Corrupt);
        }
        passed = block.place + taken(table, &block);
    }
    Ok(())
}
