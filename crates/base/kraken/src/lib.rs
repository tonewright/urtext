// SPDX-FileCopyrightText: 2016 Powzix, for ooz
// SPDX-FileCopyrightText: the authors of oozextract
// SPDX-FileCopyrightText: 2026 stringwright, changed
// SPDX-License-Identifier: GPL-3.0-or-later

//! Oodle's Kraken decoded: a compressed block, as a 256 KB quantum after another under its two-byte header, into the
//! bytes it was made from. Derived from oozextract's Kraken path (MIT, `LICENSE-MIT`), itself a port of ooz (Copyright
//! (C) 2016 Powzix, GPL-3.0-or-later); every other Oodle format refused. A malformed block is refused as `Corrupt`: no
//! read or write leaves its slices.

#![allow(unsafe_code)]

mod entropy;
mod fetch;
mod huffman;
mod lz;
mod offsets;
mod rice;
mod runs;
mod tans;

use fetch::be24;

const QUANTUM: usize = 0x40000;
const QUANTUM_LEAST: u64 = 6;
const CHUNK: usize = 0x20000;
const SCRATCH: usize = 0x80000;
const KRAKEN: u8 = 6;

/// Why a block was not decoded: the part of it that is malformed, or not Kraken.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Corrupt(pub &'static str);

impl std::fmt::Display for Corrupt {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "a Kraken block's {} is malformed", self.0)
    }
}

impl std::error::Error for Corrupt {}

pub(crate) type Res<T> = Result<T, Corrupt>;

pub(crate) fn check(holds: bool, what: &'static str) -> Res<()> {
    if holds {
        Ok(())
    } else {
        Err(Corrupt(what))
    }
}

/// The most bytes a block of `stored` bytes decodes to: a compressed quantum takes six bytes or more, whatever it holds,
/// and one stored as it is takes more than it gives. A caller
/// that is told a block's size asks this before it makes room for it.
pub fn most(stored: u64) -> u64 {
    (stored / QUANTUM_LEAST).saturating_mul(QUANTUM as u64).saturating_add(stored)
}

/// What decodes Kraken blocks, keeping its working buffers from one block to the next: one a thread.
pub struct Decoder {
    scratch: Vec<u8>,
    offsets: Vec<i32>,
    lengths: Vec<i32>,
}

impl Default for Decoder {
    fn default() -> Self {
        Decoder { scratch: vec![0; SCRATCH], offsets: Vec::new(), lengths: Vec::new() }
    }
}

impl Decoder {
    /// `src`, one compressed block, decoded into the whole of `dst`, whose length is the block's decompressed size;
    /// the bytes made, which are `dst.len()`.
    pub fn decode(&mut self, src: &[u8], dst: &mut [u8]) -> Result<usize, Corrupt> {
        let (mut at, mut made, mut base, mut header) = (0, 0, 0, Header::default());
        while made < dst.len() {
            if made % QUANTUM == 0 {
                header = Header::read(src, &mut at)?;
            }
            if made == 0 || header.restart {
                base = made;
            }
            let left = (dst.len() - made).min(QUANTUM);
            let out = &mut dst[made..made + left];
            if header.uncompressed {
                out.copy_from_slice(src.get(at..at + left).ok_or(Corrupt("stored quantum"))?);
                at += left;
            } else {
                self.quantum(src, &mut at, &mut dst[base..], made - base, left, header.checksums)?;
            }
            made += left;
        }
        Ok(made)
    }

    fn quantum(&mut self, src: &[u8], at: &mut usize, window: &mut [u8], pos: usize, left: usize, checksums: bool) -> Res<()> {
        check(src.len() >= *at + 3, "quantum header")?;
        let v = be24(src, *at as isize) as usize;
        let size = v & 0x3FFFF;
        if size == 0x3FFFF {
            check(v >> 18 == 1, "quantum header")?;
            let value = *src.get(*at + 3).ok_or(Corrupt("quantum header"))?;
            window[pos..pos + left].fill(value);
            *at += 4;
            return Ok(());
        }
        *at += if checksums { 6 } else { 3 };
        let size = size + 1;
        check(size <= left, "quantum's size")?;
        let input = src.get(*at..*at + size).ok_or(Corrupt("quantum's size"))?;
        *at += size;
        if size == left {
            window[pos..pos + left].copy_from_slice(input);
            return Ok(());
        }
        let used = self.chunks(input, window, pos, pos + left)?;
        check(used == size, "quantum's size")
    }

    fn chunks(&mut self, input: &[u8], window: &mut [u8], mut pos: usize, end: usize) -> Res<usize> {
        let mut src = 0;
        while pos < end {
            let count = (end - pos).min(CHUNK);
            check(input.len() - src >= 4, "chunk header")?;
            let header = be24(input, src as isize) as usize;
            let used = if header & 0x800000 == 0 {
                let (used, made) = entropy::bytes(input, src, input.len(), &mut window[pos..pos + count], &mut self.scratch, 0)?;
                check(made == count, "chunk's size")?;
                used
            } else {
                src += 3;
                let used = header & 0x7FFFF;
                let mode = (header >> 19) & 0xF;
                check(used <= input.len() - src, "chunk's size")?;
                if used < count {
                    let streams = lz::Streams::read(input, src, src + used, window, pos, count, mode, &mut self.scratch, &mut self.offsets, &mut self.lengths)?;
                    runs::run(&streams, &self.scratch, input, window, pos, count, &self.offsets, &self.lengths)?;
                } else {
                    check(used == count && mode == 0, "stored chunk")?;
                    window[pos..pos + count].copy_from_slice(&input[src..src + count]);
                }
                used
            };
            src += used;
            pos += count;
        }
        Ok(src)
    }
}

#[derive(Default)]
struct Header {
    restart: bool,
    uncompressed: bool,
    checksums: bool,
}

impl Header {
    fn read(src: &[u8], at: &mut usize) -> Res<Header> {
        let (&b1, &b2) = (src.get(*at).ok_or(Corrupt("block header"))?, src.get(*at + 1).ok_or(Corrupt("block header"))?);
        check(b1 & 0xF == 0xC && (b1 >> 4) & 3 == 0, "block header")?;
        check(b2 & 0x7F == KRAKEN, "block header, not Kraken,")?;
        *at += 2;
        Ok(Header { restart: b1 >> 7 == 1, uncompressed: (b1 >> 6) & 1 == 1, checksums: b2 >> 7 == 1 })
    }
}

#[cfg(test)]
mod tests;
