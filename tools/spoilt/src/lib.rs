// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Every reader of Urtext over any bytes at all, one function a reader: each reads what it can through the calls a host
//! makes and is refused the rest. None may panic, hang, or answer otherwise the second time. The tests here run them
//! over files spoilt at random, and `tools/fuzz` over what a fuzzer finds.

mod codecs;
mod container;
mod game;
mod packages;
mod pak;
mod seeds;

pub use codecs::{bc7, blocks, kraken, lz4, runs};
pub use container::container;
pub use packages::{bundle, library, mappings, package, shader};
pub use pak::pak;
pub use seeds::seeds;

/// One reader over any bytes, answering whether it took them for its kind of file.
pub type Reader = fn(&[u8]) -> bool;

/// Every reader, by the name its fuzz target has.
pub const READERS: [(&str, Reader); 12] = [("kraken", kraken), ("runs", runs), ("lz4", lz4), ("blocks", blocks), ("bc7", bc7), ("pak", pak), ("container", container), ("package", package), ("bundle", bundle), ("mappings", mappings), ("library", library), ("shader", shader)];

/// `first` and `second` as one input a reader of two files takes, under `flags`: the flags, where the first ends, both.
pub fn joined(flags: u8, first: &[u8], second: &[u8]) -> Vec<u8> {
    [&[flags][..], &(first.len() as u32).to_le_bytes(), first, second].concat()
}

fn parted(input: &[u8]) -> Option<(u8, &[u8], &[u8])> {
    let (head, rest) = input.split_first_chunk::<5>()?;
    let at = u32::from_le_bytes([head[1], head[2], head[3], head[4]]) as usize % (rest.len() + 1);
    let (first, second) = rest.split_at(at);
    Some((head[0], first, second))
}
