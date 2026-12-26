// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The compressed blocks Unreal Engine cuts a file into, decoded by the codec their container names.

#![warn(missing_debug_implementations)]

use std::fmt;
use std::borrow::Cow;
use std::ops::Range;

use urtext_cursor::Refused;
use zlib_rs::{decompress_slice, Inflate, InflateConfig, InflateFlush, ReturnCode, Status};
use zstd_safe::DCtx;

const WINDOW: u8 = 15;
const GZIP: i32 = 16;

/// A codec a container's blocks are in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Codec {
    /// Oodle's: Kraken, Mermaid, Selkie or Leviathan, as the block itself says.
    Oodle,
    /// LZ4, a bare block.
    Lz4,
    /// Deflate in Zlib's frame.
    Zlib,
    /// Deflate in Gzip's frame.
    Gzip,
    /// Zstandard.
    Zstd,
}

impl Codec {
    /// The codec a container names `name`, whatever its case; none for one this crate does not know.
    pub fn named(name: &str) -> Option<Codec> {
        let codecs = [("Oodle", Codec::Oodle), ("LZ4", Codec::Lz4), ("Zlib", Codec::Zlib), ("Gzip", Codec::Gzip), ("Zstd", Codec::Zstd)];
        codecs.into_iter().find(|(known, _)| known.eq_ignore_ascii_case(name)).map(|(_, codec)| codec)
    }

    /// The codec whose mark `packed` begins with, where its container names none; LZ4 has none, and may begin as another does.
    pub fn marked(packed: &[u8]) -> Option<Codec> {
        match *packed {
            [first, second, ..] if first & 0x8f == 8 && u16::from_be_bytes([first, second]) % 31 == 0 => Some(Codec::Zlib),
            [0x1f, 0x8b, ..] => Some(Codec::Gzip),
            [0x28, 0xb5, 0x2f, 0xfd, ..] => Some(Codec::Zstd),
            _ => kraken::marked(packed).then_some(Codec::Oodle),
        }
    }

    /// The most bytes a block of `packed` bytes could hold, so no room is made for more.
    pub fn most(self, packed: u64) -> u64 {
        match self {
            Codec::Oodle => kraken::most(packed),
            Codec::Lz4 => lz4_block::most(packed),
            // A match of 258 bytes takes two bits at the least.
            Codec::Zlib | Codec::Gzip => packed.saturating_mul(1032),
            // A block of 128 KB of one byte takes four.
            Codec::Zstd => (packed / 4).saturating_mul(1 << 17),
        }
    }
}

/// The codecs a container names, by the number its entries state one with: 0 for none, then each name in turn.
pub struct Codecs(Vec<(String, Option<Codec>)>);

impl fmt::Debug for Codecs {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Codecs").finish_non_exhaustive()
    }
}

impl Codecs {
    /// Those `names` gives, from number 1.
    pub fn new<N: AsRef<str>>(names: impl IntoIterator<Item = N>) -> Codecs {
        Codecs(names.into_iter().map(|name| (name.as_ref().to_string(), Codec::named(name.as_ref()))).collect())
    }


    /// The codec of number `n`, refused by its name where this crate does not know it.
    pub fn get(&self, n: u32) -> Result<Codec, Refused> {
        let unread = |name: &str| Refused::Compression(name.to_string());
        let (name, codec) = (n as usize).checked_sub(1).and_then(|n| self.0.get(n)).filter(|(name, _)| !name.is_empty()).ok_or_else(|| unread("unnamed"))?;
        codec.ok_or_else(|| unread(name))
    }
}

/// The names in `bytes`, each in `width` of them with zeros after it, an empty one too.
pub fn names(bytes: &[u8], width: usize) -> impl Iterator<Item = Cow<'_, str>> {
    bytes.chunks_exact(width.max(1)).map(|name| String::from_utf8_lossy(name.split(|&b| b == 0).next().unwrap_or_default()))
}

/// What decodes blocks, keeping each codec's state from one to the next: one a worker.
#[derive(Default)]
pub struct Blocks {
    kraken: Option<kraken::Decoder>,
    zlib: Option<Inflate>,
    zstd: Option<DCtx<'static>>,
    whole: Vec<u8>,
}

impl fmt::Debug for Blocks {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Blocks").finish_non_exhaustive()
    }
}

impl Blocks {
    /// Puts the bytes `part` of the `size` that `packed` holds at `at` in `out`, over what is there, and answers where they
    /// end. `out` grows a block at a time, and by no more than its codec could pack, as a size is the file's word until
    /// its block decodes; what it holds from another file is written over, not cleared first.
    pub fn put(&mut self, codec: Codec, packed: &[u8], size: u64, part: Range<u64>, out: &mut Vec<u8>, at: usize) -> Result<usize, Refused> {
        if size > codec.most(packed.len() as u64) || part.start > part.end || part.end > size {
            return Err(Refused::Corrupt);
        }
        let end = at + (part.end - part.start) as usize;
        room(out, end)?;
        if part == (0..size) {
            self.decode(codec, packed, &mut out[at..end])?;
            return Ok(end);
        }
        let mut whole = std::mem::take(&mut self.whole);
        let decoded = room(&mut whole, size as usize).and_then(|()| self.decode(codec, packed, &mut whole[..size as usize]));
        if decoded.is_ok() {
            out[at..end].copy_from_slice(&whole[part.start as usize..part.end as usize]);
        }
        self.whole = whole;
        decoded.map(|()| end)
    }

    /// Decodes `packed` into the whole of `out`, refused where it holds fewer bytes or, in any codec but Oodle's,
    /// more.
    pub fn decode(&mut self, codec: Codec, packed: &[u8], out: &mut [u8]) -> Result<(), Refused> {
        let filled = match codec {
            Codec::Oodle => self.kraken.get_or_insert_default().decode(packed, out).is_ok_and(|made| made == out.len()),
            Codec::Lz4 => lz4_block::decode(packed, out).is_ok(),
            Codec::Zlib => {
                let zlib = self.zlib.get_or_insert_with(|| Inflate::new(true, WINDOW));
                zlib.reset(true);
                zlib.decompress(packed, out, InflateFlush::Finish) == Ok(Status::StreamEnd) && zlib.total_out() == out.len() as u64
            }
            Codec::Gzip => {
                let len = out.len();
                let (made, end) = decompress_slice(out, packed, InflateConfig { window_bits: i32::from(WINDOW) + GZIP });
                end == ReturnCode::Ok && made.len() == len
            }
            Codec::Zstd => self.zstd.get_or_insert_with(DCtx::create).decompress(out, packed) == Ok(out.len()),
        };
        if filled { Ok(()) } else { Err(Refused::Corrupt) }
    }
}

/// Makes `out` hold `len` bytes or more, refused where there is no memory for them.
pub fn room(out: &mut Vec<u8>, len: usize) -> Result<(), Refused> {
    if let Some(more) = len.checked_sub(out.len()) {
        out.try_reserve(more).map_err(|_| Refused::Layout("a block's size"))?;
        out.resize(len, 0);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use urtext_unreal_fixtures::Packing;

    const PACKINGS: [Packing; 5] = [Packing::Oodle, Packing::Lz4, Packing::Zlib, Packing::Gzip, Packing::Zstd];

    #[test]
    fn a_block_of_each_codec_fills_the_room_it_was_said_to_and_no_larger() {
        let data: Vec<u8> = (0..70_000u32).map(|n| (n % 7_919 * (n / 97) % 61) as u8).collect();
        let mut blocks = Blocks::default();
        for packing in PACKINGS.into_iter().chain(PACKINGS) {
            let codec = Codec::named(&packing.name().to_ascii_uppercase()).expect("a codec");
            let packed = packing.pack(&data);
            assert!(codec.most(packed.len() as u64) >= data.len() as u64);
            assert_eq!(Codec::marked(&packed), (codec != Codec::Lz4).then_some(codec));
            let under = if codec == Codec::Oodle { Ok(()) } else { Err(Refused::Corrupt) };
            for (size, read) in [(data.len(), Ok(())), (data.len() + 1, Err(Refused::Corrupt)), (data.len() - 1, under)] {
                let mut out = vec![0xa5; size];
                assert_eq!(blocks.decode(codec, &packed, &mut out), read, "{codec:?} in {size}");
                assert!(read.is_err() || out == data[..size]);
            }
            assert_eq!(blocks.decode(codec, &packed[..packed.len() / 2], &mut vec![0; data.len()]), Err(Refused::Corrupt), "{codec:?} cut");
        }
    }

    #[test]
    fn a_part_of_a_block_is_put_where_it_is_asked_and_the_whole_of_it_too() {
        let data: Vec<u8> = (0..900u32).map(|n| (n % 91) as u8).collect();
        let (packed, mut blocks, mut out, mut at) = (Packing::Lz4.pack(&data), Blocks::default(), vec![9; 40], 2);
        for part in [5..9, 0..900, 900..900] {
            at = blocks.put(Codec::Lz4, &packed, 900, part, &mut out, at).expect("decodes");
        }
        assert_eq!(out, [&[9, 9][..], &data[5..9], &data].concat());
        assert_eq!(blocks.put(Codec::Lz4, &packed, 1 << 40, 0..1, &mut out, 0), Err(Refused::Corrupt));
    }

    #[test]
    fn a_codec_is_told_by_its_number_among_those_named_and_one_not_known_is_refused_by_name() {
        let codecs = Codecs::new(names(b"zlib\0\0\0\0\0\0\0\0\0\0\0\0Custom\0\0Oodle\0\0\0", 8));
        let refused = |name: &str| Err(Refused::Compression(name.to_string()));
        assert_eq!([0, 1, 2, 3, 4, 5].map(|n| codecs.get(n)), [refused("unnamed"), Ok(Codec::Zlib), refused("unnamed"), refused("Custom"), Ok(Codec::Oodle), refused("unnamed")]);
    }

    #[test]
    fn the_most_a_block_could_hold_is_never_under_what_one_byte_over_and_over_packs_to() {
        let data = vec![7; 1 << 20];
        for packing in PACKINGS {
            let codec = Codec::named(packing.name()).expect("a codec");
            assert!(codec.most(packing.pack(&data).len() as u64) >= data.len() as u64, "{codec:?}");
        }
    }
}
