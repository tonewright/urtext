// SPDX-FileCopyrightText: 2016 Powzix, for ooz
// SPDX-FileCopyrightText: the authors of oozextract
// SPDX-FileCopyrightText: 2026 stringwright, changed
// SPDX-License-Identifier: GPL-3.0-or-later

//! Decodes blocks compressed by Oodle's Kraken, Mermaid, Selkie and Leviathan. Older Oodle formats are not supported.
//!
//! A block is a row of quanta of 256 KB, each with a two-byte header that names its codec. A malformed block fails with
//! [`Refused::Corrupt`], and never makes the decoder read or write outside its slices. Derived from oozextract (MIT,
//! `LICENSE-MIT`), itself a port of ooz (Copyright (C) 2016 Powzix, GPL-3.0-or-later).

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
// Two headers, of two and three bytes, and one byte to repeat.
const QUANTUM_LEAST: u64 = 2 + 3 + 1;
// The size in a quantum's header, of 18 bits, if the quantum is one byte repeated.
const REPEATED: usize = (1 << 18) - 1;
const CHUNK: usize = 0x20000;
// The flag of a chunk of runs and matches, not of one entropy stream.
const LZ: usize = 0x800000;
// For the streams of a chunk. One that needs more is refused, and no file tried has one.
const SCRATCH: usize = 4 * CHUNK;

/// The reason a block was not decoded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Refused {
    /// It is packed by another codec of Oodle's, by the number that Oodle gives it.
    Codec(u8),
    /// The part of it that the text names is malformed.
    Corrupt(&'static str),
}

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Refused::Codec(codec) => write!(f, "Oodle's codec {codec} is not supported"),
            Refused::Corrupt(part) => write!(f, "an Oodle block's {part} is malformed"),
        }
    }
}

impl std::error::Error for Refused {}

impl From<Corrupt> for Refused {
    fn from(Corrupt(part): Corrupt) -> Refused {
        Refused::Corrupt(part)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Corrupt(pub(crate) &'static str);

pub(crate) type Res<T> = Result<T, Corrupt>;

pub(crate) fn check(holds: bool, what: &'static str) -> Res<()> {
    if holds {
        Ok(())
    } else {
        Err(Corrupt(what))
    }
}

/// Returns the most bytes a block of `stored` bytes could decode to. Check a stated size against this before
/// allocating.
pub fn most(stored: u64) -> u64 {
    (stored / QUANTUM_LEAST).saturating_mul(QUANTUM as u64).saturating_add(stored)
}

/// Whether `packed` begins like a block of one of these codecs. Other data may begin so too.
pub fn marked(packed: &[u8]) -> bool {
    Header::read(packed, &mut 0).is_ok()
}

// These codecs share quanta, chunks and entropy streams. They differ in how a chunk states its runs of literals and
// matches, which is what the `chunk` function of each module decodes.
#[derive(Clone, Copy, Default)]
enum Codec {
    #[default]
    Kraken,
    // Selkie too, which is the same format written by a faster encoder.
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

// An LZ chunk: `input[src..end]` decodes to `count` bytes at `pos` of its window.
struct Chunk<'a> {
    input: &'a [u8],
    src: usize,
    end: usize,
    pos: usize,
    count: usize,
    mode: usize,
}

// Buffers reused from one chunk to the next. What they hold is stale; only their capacity is kept.
struct Room {
    scratch: Vec<u8>,
    offsets: Vec<i32>,
    lengths: Vec<i32>,
    near: Vec<[u8; 2]>,
    far: Vec<u32>,
}

/// Decodes blocks. Keep one per thread, as it reuses its buffers.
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
    /// Decodes the block `src` into the whole of `dst`, whose length must be the block's decoded size. Bytes of `src`
    /// after the block are ignored.
    pub fn decode(&mut self, src: &[u8], dst: &mut [u8]) -> Result<(), Refused> {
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
        Ok(())
    }

    fn quantum(&mut self, header: &Header, src: &[u8], at: &mut usize, window: &mut [u8], pos: usize, left: usize) -> Res<()> {
        check(src.len() >= *at + 3, "quantum header")?;
        let v = be24(src, *at as isize) as usize;
        let size = v & REPEATED;
        if size == REPEATED {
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
            let used = if header & LZ == 0 {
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
    fn read(src: &[u8], at: &mut usize) -> Result<Header, Refused> {
        let (&b1, &b2) = (src.get(*at).ok_or(Corrupt("block header"))?, src.get(*at + 1).ok_or(Corrupt("block header"))?);
        check(b1 & 0xF == 0xC && (b1 >> 4) & 3 == 0, "block header")?;
        let codec = Codec::named(b2 & 0x7F).ok_or(Refused::Codec(b2 & 0x7F))?;
        *at += 2;
        Ok(Header { codec, restart: b1 >> 7 == 1, uncompressed: (b1 >> 6) & 1 == 1, checksums: b2 >> 7 == 1 })
    }
}

#[cfg(test)]
mod tests;
