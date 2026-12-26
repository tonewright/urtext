// SPDX-FileCopyrightText: 2016 Powzix, for ooz
// SPDX-FileCopyrightText: the authors of oozextract
// SPDX-FileCopyrightText: 2026 stringwright, changed
// SPDX-License-Identifier: GPL-3.0-or-later

//! Oodle's Kraken and the codecs of its family decoded, Mermaid, Selkie and Leviathan: a compressed block, as a 256 KB
//! quantum after another under its two-byte header, which names its codec, into the bytes it was made from. Derived from
//! oozextract (MIT, `LICENSE-MIT`), itself a port of ooz (Copyright (C) 2016 Powzix, GPL-3.0-or-later); every older Oodle
//! format refused. A malformed block is refused as `Corrupt`: no read or write leaves its slices.

#![warn(missing_debug_implementations)]

#![allow(unsafe_code)]

mod copies;
mod entropy;
mod fetch;
mod huffman;
mod kraken;
mod leviathan;
mod mermaid;
mod offsets;
mod rice;
mod stream;
mod tans;

use std::fmt;
use fetch::be24;

const QUANTUM: usize = 0x40000;
const QUANTUM_LEAST: u64 = 6;
const CHUNK: usize = 0x20000;
const SCRATCH: usize = 0x80000;

/// Why a block was not decoded: the part of it that is malformed, or its codec where that is none of the family.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Corrupt(pub &'static str);

impl std::fmt::Display for Corrupt {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "an Oodle block's {} is malformed", self.0)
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

/// Whether `packed` begins as a block of one of these codecs does. Bytes of another kind may too.
pub fn marked(packed: &[u8]) -> bool {
    Header::read(packed, &mut 0).is_ok()
}

// A codec of the family. All cut a block into the same quanta and chunks and pack their streams alike, and differ in how a
// chunk states its runs: each is a module whose `chunk` makes one.
#[derive(Clone, Copy, Default)]
enum Codec {
    #[default]
    Kraken,
    // Selkie too, which is the same format packed by a hastier encoder.
    Mermaid,
    Leviathan,
}

impl Codec {
    fn named(byte: u8) -> Option<Codec> {
        match byte {
            6 => Some(Codec::Kraken),
            10 => Some(Codec::Mermaid),
            12 => Some(Codec::Leviathan),
            _ => None,
        }
    }

    fn chunk(self, chunk: &Chunk, window: &mut [u8], room: &mut Room) -> Res<()> {
        match self {
            Codec::Kraken => kraken::chunk(chunk, window, room),
            Codec::Mermaid => mermaid::chunk(chunk, window, room),
            Codec::Leviathan => leviathan::chunk(chunk, window, room),
        }
    }
}

// An LZ chunk: `input[src..end]`, which makes `count` bytes at `pos` of its window.
struct Chunk<'a> {
    input: &'a [u8],
    src: usize,
    end: usize,
    pos: usize,
    count: usize,
    mode: usize,
}

// What a codec works in, kept from one chunk to the next: only its room is, never what it holds.
struct Room {
    scratch: Vec<u8>,
    offsets: Vec<i32>,
    lengths: Vec<i32>,
    near: Vec<[u8; 2]>,
    far: Vec<u32>,
}

/// What decodes blocks of the family, keeping its working buffers from one block to the next: one a thread.
pub struct Decoder(Room);

impl fmt::Debug for Decoder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Decoder").finish_non_exhaustive()
    }
}

impl Default for Decoder {
    fn default() -> Self {
        Decoder(Room { scratch: vec![0; SCRATCH], offsets: Vec::new(), lengths: Vec::new(), near: Vec::new(), far: Vec::new() })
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
                self.quantum(&header, src, &mut at, &mut dst[base..], made - base, left)?;
            }
            made += left;
        }
        Ok(made)
    }

    fn quantum(&mut self, header: &Header, src: &[u8], at: &mut usize, window: &mut [u8], pos: usize, left: usize) -> Res<()> {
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
        *at += if header.checksums { 6 } else { 3 };
        let size = size + 1;
        check(size <= left, "quantum's size")?;
        let input = src.get(*at..*at + size).ok_or(Corrupt("quantum's size"))?;
        *at += size;
        if size == left {
            window[pos..pos + left].copy_from_slice(input);
            return Ok(());
        }
        let used = self.chunks(header.codec, input, window, pos, pos + left)?;
        check(used == size, "quantum's size")
    }

    fn chunks(&mut self, codec: Codec, input: &[u8], window: &mut [u8], mut pos: usize, end: usize) -> Res<usize> {
        let mut src = 0;
        while pos < end {
            let count = (end - pos).min(CHUNK);
            check(input.len() - src >= 4, "chunk header")?;
            let header = be24(input, src as isize) as usize;
            let used = if header & 0x800000 == 0 {
                let (used, made) = entropy::bytes(input, src, input.len(), &mut window[pos..pos + count], &mut self.0.scratch, 0)?;
                check(made == count, "chunk's size")?;
                used
            } else {
                src += 3;
                let used = header & 0x7FFFF;
                let mode = (header >> 19) & 0xF;
                check(used <= input.len() - src, "chunk's size")?;
                if used < count {
                    codec.chunk(&Chunk { input, src, end: src + used, pos, count, mode }, window, &mut self.0)?;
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
    codec: Codec,
    restart: bool,
    uncompressed: bool,
    checksums: bool,
}

impl Header {
    fn read(src: &[u8], at: &mut usize) -> Res<Header> {
        let (&b1, &b2) = (src.get(*at).ok_or(Corrupt("block header"))?, src.get(*at + 1).ok_or(Corrupt("block header"))?);
        check(b1 & 0xF == 0xC && (b1 >> 4) & 3 == 0, "block header")?;
        let codec = Codec::named(b2 & 0x7F).ok_or(Corrupt("block header, of no codec known,"))?;
        *at += 2;
        Ok(Header { codec, restart: b1 >> 7 == 1, uncompressed: (b1 >> 6) & 1 == 1, checksums: b2 >> 7 == 1 })
    }
}

#[cfg(test)]
mod tests;
