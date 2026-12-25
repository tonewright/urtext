// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Kraken blocks made in memory for tests, part by part as `kraken` reads them: a quantum, its chunks, its entropy
//! streams, and LZ runs with what they decode to. It writes what a decoder must take, not what an encoder would choose.

mod arrays;
mod bits;
mod huffman;
mod lz;

pub use arrays::arrays;
pub use huffman::{huffman, MOST_SYMBOLS};
pub use lz::{Back, Distances, Lz, Run};

/// The header byte that names Kraken.
pub const KRAKEN: u8 = 6;

/// `payload`, the chunks of one quantum, as a block under its header.
pub fn quantum(payload: &[u8]) -> Vec<u8> {
    let v = payload.len() - 1;
    let mut out = vec![0x8c, KRAKEN, (v >> 16) as u8, (v >> 8) as u8, v as u8];
    out.extend_from_slice(payload);
    out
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

/// An LZ chunk of `payload`, its literals each added to the byte its last match stood back where `mode` is 0 and taken
/// as they are where it is 1; a stored chunk where `payload` is as long as what it decodes to.
pub fn chunk(mode: u8, payload: &[u8]) -> Vec<u8> {
    let used = payload.len();
    let mut out = vec![0x80 | mode << 3 | (used >> 16) as u8 & 7, (used >> 8) as u8, used as u8];
    out.extend_from_slice(payload);
    out
}
