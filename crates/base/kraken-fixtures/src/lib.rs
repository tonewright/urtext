// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Makes blocks of Oodle's Kraken, Mermaid and Leviathan in memory, to test the `kraken` crate. The blocks are valid,
//! but not what a real encoder would choose to write.

mod arrays;
mod bits;
mod huffman;
mod leviathan;
mod lz;
mod mermaid;
mod stated;

pub use arrays::{arrays, gathered};
pub use huffman::{coded, huffman};
pub use leviathan::{Leviathan, Written};
pub use lz::{Back, Lz, Run};
pub use mermaid::{Mermaid, Step};
pub use stated::Distances;

/// The header byte that names Kraken.
pub const KRAKEN: u8 = 6;

/// The header byte that names Mermaid and Selkie.
pub const MERMAID: u8 = 10;

/// The header byte that names Leviathan.
pub const LEVIATHAN: u8 = 12;

/// Returns a Kraken block of one quantum, whose chunks are `payload`.
pub fn quantum(payload: &[u8]) -> Vec<u8> {
    quantum_of(KRAKEN, payload)
}

/// Returns a block of one quantum, whose header names `codec` and whose chunks are `payload`.
pub fn quantum_of(codec: u8, payload: &[u8]) -> Vec<u8> {
    let v = payload.len() - 1;
    let mut out = vec![0x8c, codec, (v >> 16) as u8, (v >> 8) as u8, v as u8];
    out.extend_from_slice(payload);
    out
}

/// The most bytes a chunk decodes to.
pub const CHUNK: usize = 1 << 17;

// A block's first LZ chunk begins with eight stored bytes. Any other follows a whole chunk, stored here.
fn block_of(codec: u8, before: &[u8], mode: u8, payload: &[u8]) -> Vec<u8> {
    let chunks = match before.len() {
        8 => chunk(mode, &[before, payload].concat()),
        CHUNK => [chunk(0, before), chunk(mode, payload)].concat(),
        other => panic!("an LZ chunk follows 8 bytes or {CHUNK}, not {other}"),
    };
    quantum_of(codec, &chunks)
}

/// Returns an entropy stream that holds `packed` and decodes to `size` bytes. `kind` is 0 for stored, 1 for tANS, 2 and
/// 4 for Huffman, 3 for run lengths and 5 for nested streams. For kind 0, `size` is ignored.
pub fn stream(kind: u8, packed: &[u8], size: usize) -> Vec<u8> {
    let mut out = if kind == 0 {
        vec![(packed.len() >> 16) as u8, (packed.len() >> 8) as u8, packed.len() as u8]
    } else {
        let bits = ((size as u32 - 1) & 0x3fff) << 18 | packed.len() as u32;
        let mut head = vec![kind << 4 | ((size - 1) >> 14) as u8 & 0xf];
        head.extend_from_slice(&bits.to_be_bytes());
        head
    };
    out.extend_from_slice(packed);
    out
}

/// Returns an LZ chunk that holds `payload`. `mode` says how the literals are stored: 0 adds each to the byte at the
/// last match's distance, and 1 stores them as they are. Leviathan has more modes, in the order of [`Written::ALL`]. A
/// chunk whose `payload` is as long as what it decodes to is read as a stored chunk.
pub fn chunk(mode: u8, payload: &[u8]) -> Vec<u8> {
    let used = payload.len();
    let mut out = vec![0x80 | mode << 3 | (used >> 16) as u8 & 7, (used >> 8) as u8, used as u8];
    out.extend_from_slice(payload);
    out
}
