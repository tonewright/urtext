// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Runs every reader of Urtext over arbitrary bytes, with one function for each reader. A reader may refuse its input,
//! but must not panic, hang, or give another answer the second time. `tools/fuzz` runs
//! a fuzzer over them, from the files of [`seeds`].

mod codecs;
mod container;
mod game;
mod packages;
mod pak;
mod seeds;
mod unity;

pub use codecs::{bc7, blocks, crunched, kraken, runs};
pub use container::container;
pub use packages::{bundle, library, mappings, package, shader};
pub use pak::pak;
pub use seeds::seeds;
pub use unity::{archive, layouts, model, page, scrambled, serialized, skeleton, trees};

/// A reader over arbitrary bytes, which returns whether it accepted them.
pub type Reader = fn(&[u8]) -> bool;

/// Every reader, with the name of its fuzz target.
pub const READERS: [(&str, Reader); 20] = [("kraken", kraken), ("runs", runs), ("blocks", blocks), ("bc7", bc7), ("crunched", crunched), ("pak", pak), ("container", container), ("package", package), ("bundle", bundle), ("mappings", mappings), ("library", library), ("shader", shader), ("archive", archive), ("scrambled", scrambled), ("serialized", serialized), ("page", page), ("trees", trees), ("layouts", layouts), ("model", model), ("skeleton", skeleton)];

/// Returns two files as one input: a byte of `flags`, the size of `first` in 4 bytes, then both files.
pub fn joined(flags: u8, first: &[u8], second: &[u8]) -> Vec<u8> {
    [&[flags][..], &(first.len() as u32).to_le_bytes(), first, second].concat()
}

fn parted(input: &[u8]) -> Option<(u8, &[u8], &[u8])> {
    let (head, rest) = input.split_first_chunk::<5>()?;
    let at = u32::from_le_bytes([head[1], head[2], head[3], head[4]]) as usize % (rest.len() + 1);
    let (first, second) = rest.split_at(at);
    Some((head[0], first, second))
}
