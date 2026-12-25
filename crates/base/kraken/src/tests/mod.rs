// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;
use kraken_fixtures::{chunk, huffman, quantum, stream, KRAKEN};

mod blocks;
mod leftovers;
mod leviathan;
mod lz;
mod mermaid;
mod refused;
mod streams;

fn packed(halves: bool) -> impl Fn(&[u8]) -> Vec<u8> {
    move |bytes| huffman(bytes, halves).unwrap_or_else(|| stream(0, bytes, 0))
}

// Whether a block of this many bytes is left out: Miri takes minutes over a whole chunk, and every path is in the short ones.
fn too_long(len: usize) -> bool {
    cfg!(miri) && len >= CHUNK
}

// A whole chunk for another to follow.
fn ground() -> Vec<u8> {
    (0..CHUNK).map(|n| (n % 251) as u8).collect()
}

// What a block decodes to, no byte past it touched whether it is refused or not.
fn decoded(src: &[u8], len: usize) -> Res<Vec<u8>> {
    let mut out = vec![0xc3; len + 64];
    let made = Decoder::default().decode(src, &mut out[..len]);
    assert!(out[len..].iter().all(|&byte| byte == 0xc3), "written past the end");
    made.map(|made| out[..made].to_vec())
}
