// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;
use kraken_fixtures::{chunk, coded, quantum, stream, KRAKEN};

mod blocks;
mod leftovers;
mod leviathan;
mod lz;
mod mermaid;
mod refused;
mod streams;

fn packed(halves: bool) -> impl Fn(&[u8]) -> Vec<u8> {
    move |bytes| coded(bytes, halves)
}

// Miri takes minutes over a whole chunk, and the short blocks cover every path.
fn too_long(len: usize) -> bool {
    cfg!(miri) && len >= CHUNK
}

fn ground() -> Vec<u8> {
    (0..CHUNK).map(|n| (n % 251) as u8).collect()
}

fn decoded(src: &[u8], len: usize) -> Result<Vec<u8>, Refused> {
    let mut out = vec![0xc3; len + 64];
    let made = Decoder::default().decode(src, &mut out[..len]);
    assert!(out[len..].iter().all(|&byte| byte == 0xc3), "written past the end");
    made.map(|()| out[..len].to_vec())
}
