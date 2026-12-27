// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Packs blocks in memory for tests, in each codec that `urtext-blocks` reads.

#![warn(missing_debug_implementations)]

use std::collections::HashMap;
use std::io::Write;

use lzma_rust2::{LzmaOptions, LzmaWriter};
use zlib_rs::{compress_bound, compress_slice, DeflateConfig, ReturnCode};

/// A codec for compressed blocks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Packing {
    /// Oodle, as a block that stores its bytes uncompressed.
    Oodle,
    /// LZ4, as a bare block.
    Lz4,
    /// LZMA: the coder's properties in 5 bytes, then the stream.
    Lzma,
    /// Deflate in a Zlib frame.
    Zlib,
    /// Deflate in a Gzip frame.
    Gzip,
    /// Zstandard.
    Zstd,
}

impl Packing {
    /// Returns `data` as one block.
    pub fn pack(self, data: &[u8]) -> Vec<u8> {
        match self {
            Packing::Oodle => [&[0x4c, 0x06][..], data].concat(),
            Packing::Lz4 => lz4(data),
            Packing::Lzma => lzma(data),
            Packing::Zlib => deflated(data, 15),
            Packing::Gzip => deflated(data, 31),
            Packing::Zstd => {
                let mut out = vec![0; zstd_safe::compress_bound(data.len())];
                let made = zstd_safe::compress(&mut out[..], data, 3).expect("packs");
                out.truncate(made);
                out
            }
        }
    }
}

/// Returns `len` bytes that repeat after 251, so long runs compress, except as [`Packing::Oodle`]. Seeds below 251
/// differ.
pub fn patterned(len: usize, seed: usize) -> Vec<u8> {
    (0..len).map(|n| ((n * 31 + seed * 7) % 251) as u8).collect()
}

fn lzma(data: &[u8]) -> Vec<u8> {
    let options = LzmaOptions::with_preset(6);
    let mut out = [&[options.get_props()][..], &options.dict_size.to_le_bytes()].concat();
    let mut packer = LzmaWriter::new_no_header(&mut out, &options, false).expect("packs");
    packer.write_all(data).expect("packs");
    packer.finish().expect("packs");
    out
}

fn deflated(data: &[u8], window_bits: i32) -> Vec<u8> {
    let mut out = vec![0; compress_bound(data.len()) + 32];
    let (made, end) = compress_slice(&mut out, data, DeflateConfig { window_bits, ..DeflateConfig::default() });
    assert_eq!(end, ReturnCode::Ok);
    made.to_vec()
}

// LZ4 requires a block to end in at least 5 literals, and its last match to start at least 12 bytes before the end.
fn lz4(data: &[u8]) -> Vec<u8> {
    let (mut out, mut seen) = (Vec::new(), HashMap::new());
    let (mut from, mut at) = (0, 0);
    while at + 12 < data.len() {
        let back = seen.insert(&data[at..at + 4], at).map(|there| at - there).filter(|&back| back <= 0xffff);
        let Some(back) = back else {
            at += 1;
            continue;
        };
        let run = (at..data.len() - 5).take_while(|&n| data[n] == data[n - back]).count();
        sequence(&mut out, &data[from..at], Some((back, run - 4)));
        at += run;
        from = at;
    }
    sequence(&mut out, &data[from..], None);
    out
}

fn sequence(out: &mut Vec<u8>, literals: &[u8], matched: Option<(usize, usize)>) {
    let run = matched.map_or(0, |(_, run)| run);
    out.push((literals.len().min(15) << 4 | run.min(15)) as u8);
    longer(out, literals.len());
    out.extend(literals);
    if let Some((back, run)) = matched {
        out.extend((back as u16).to_le_bytes());
        longer(out, run);
    }
}

fn longer(out: &mut Vec<u8>, len: usize) {
    if let Some(mut more) = len.checked_sub(15) {
        while more >= 255 {
            out.push(255);
            more -= 255;
        }
        out.push(more as u8);
    }
}
