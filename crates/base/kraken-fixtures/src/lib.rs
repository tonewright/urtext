// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Blocks of Kraken's family made in memory for tests, part by part as `kraken` reads them: a quantum, its chunks, its
//! entropy streams, and each codec's runs with what they decode to. It writes what a decoder must take, not what an encoder would choose.

mod arrays;
mod bits;
mod huffman;
mod leviathan;
mod lz;
mod mermaid;
mod stated;

pub use arrays::{arrays, gathered};
pub use huffman::{huffman, MOST_SYMBOLS};
pub use leviathan::{Leviathan, Written};
pub use lz::{Back, Lz, Run};
pub use mermaid::{Mermaid, Step};
pub use stated::Distances;

/// The header byte that names Kraken.
pub const KRAKEN: u8 = 6;

/// The header byte that names Mermaid, and Selkie.
pub const MERMAID: u8 = 10;

/// The header byte that names Leviathan.
pub const LEVIATHAN: u8 = 12;

/// `payload`, the chunks of one quantum, as a block of Kraken under its header.
pub fn quantum(payload: &[u8]) -> Vec<u8> {
    quantum_of(KRAKEN, payload)
}

/// `payload`, the chunks of one quantum, as a block under a header that names `codec`.
pub fn quantum_of(codec: u8, payload: &[u8]) -> Vec<u8> {
    let v = payload.len() - 1;
    let mut out = vec![0x8c, codec, (v >> 16) as u8, (v >> 8) as u8, v as u8];
    out.extend_from_slice(payload);
    out
}

/// How many bytes a chunk makes at most.
pub const CHUNK: usize = 1 << 17;

// An LZ chunk of `payload` as a block, after the eight bytes it opens with or a whole chunk of others, stored.
fn block_of(codec: u8, before: &[u8], mode: u8, payload: &[u8]) -> Vec<u8> {
    let chunks = match before.len() {
        8 => chunk(mode, &[before, payload].concat()),
        CHUNK => [chunk(0, before), chunk(mode, payload)].concat(),
        other => panic!("an LZ chunk follows 8 bytes or {CHUNK}, not {other}"),
    };
    quantum_of(codec, &chunks)
}

/// An entropy stream of `kind` (0 stored, 1 tANS, 2 and 4 Huffman, 3 run lengths, 5 nested) decoding to `size` bytes,
/// which a stored one takes from `packed`.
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

/// An LZ chunk of `payload`, whose literals are written as `mode` says: each added to the byte its last match stood back
/// where it is 0, as they are where it is 1, and more ways in Leviathan. A stored chunk where `payload` is as long as what it decodes to.
pub fn chunk(mode: u8, payload: &[u8]) -> Vec<u8> {
    let used = payload.len();
    let mut out = vec![0x80 | mode << 3 | (used >> 16) as u8 & 7, (used >> 8) as u8, used as u8];
    out.extend_from_slice(payload);
    out
}
