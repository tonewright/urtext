// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

mod blocks;
mod lz;
mod refused;
mod streams;

fn quantum(payload: &[u8]) -> Vec<u8> {
    let v = payload.len() - 1;
    let mut out = vec![0x8C, KRAKEN, (v >> 16) as u8, (v >> 8) as u8, v as u8];
    out.extend_from_slice(payload);
    out
}

fn stream(kind: u8, packed: &[u8], size: usize) -> Vec<u8> {
    let mut out = if kind == 0 {
        vec![(packed.len() >> 16) as u8, (packed.len() >> 8) as u8, packed.len() as u8]
    } else {
        let bits = ((size as u32 - 1) & 0x3FFF) << 18 | packed.len() as u32;
        let mut head = vec![kind << 4 | ((size - 1) >> 14) as u8 & 0xF];
        head.extend_from_slice(&bits.to_be_bytes());
        head
    };
    out.extend_from_slice(packed);
    out
}

fn chunk(mode: u8, payload: &[u8]) -> Vec<u8> {
    let used = payload.len();
    let mut out = vec![0x80 | mode << 3 | (used >> 16) as u8 & 7, (used >> 8) as u8, used as u8];
    out.extend_from_slice(payload);
    out
}

fn decoded(src: &[u8], len: usize) -> Result<Vec<u8>, Corrupt> {
    let mut out = vec![0; len];
    Decoder::default().decode(src, &mut out)?;
    Ok(out)
}
