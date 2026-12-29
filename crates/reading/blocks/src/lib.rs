// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Decodes the compressed blocks that game engines cut their files into.

#![warn(missing_debug_implementations)]

use std::fmt;
use std::io::Read;
use std::ops::Range;

use lzma_rust2::LzmaReader;
use urtext_cursor::{room, Refused};
use zlib_rs::{decompress_slice, Inflate, InflateConfig, InflateFlush, ReturnCode, Status};
use zstd_safe::DCtx;

const WINDOW: u8 = 15;
const GZIP: i32 = 16;

/// A codec that engines pack blocks with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Codec {
    /// Oodle: Kraken, Mermaid, Selkie or Leviathan. The block says which.
    Oodle,
    /// LZ4, as a bare block without a frame.
    Lz4,
    /// LZMA without a file's header: the coder's properties in 5 bytes, then the stream.
    Lzma,
    /// Deflate in a Zlib frame.
    Zlib,
    /// Deflate in a Gzip frame.
    Gzip,
    /// Zstandard.
    Zstd,
}

impl Codec {
    /// Returns the codec whose mark `packed` begins with. LZ4 and LZMA have no mark, so their blocks give `None`, or
    /// another codec if they happen to begin like one.
    pub fn marked(packed: &[u8]) -> Option<Codec> {
        match *packed {
            [first, second, ..] if first & 0x8f == 8 && u16::from_be_bytes([first, second]) % 31 == 0 => Some(Codec::Zlib),
            [0x1f, 0x8b, ..] => Some(Codec::Gzip),
            [0x28, 0xb5, 0x2f, 0xfd, ..] => Some(Codec::Zstd),
            _ => kraken::marked(packed).then_some(Codec::Oodle),
        }
    }

    /// Returns the most bytes a block of `packed` bytes could decode to. Check a stated size against it before
    /// allocating.
    pub fn most(self, packed: u64) -> u64 {
        match self {
            Codec::Oodle => kraken::most(packed),
            Codec::Lz4 => lz4_block::most(packed),
            // LZMA codes a match of 273 bytes in 14 binary choices, of 0.022 bits each at least.
            Codec::Lzma => packed.saturating_mul(7_100),
            // Deflate codes a match of 258 bytes in two bits at least.
            Codec::Zlib | Codec::Gzip => packed.saturating_mul(1032),
            // Zstandard codes 128 KB of one repeated byte in four bytes at least.
            Codec::Zstd => (packed / 4).saturating_mul(1 << 17),
        }
    }
}

/// Decodes blocks. Keep one per thread, as it reuses its decoders.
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
    /// Decodes the whole block `packed`, whose decoded size is `size`, into the start of `out`, and returns it. `out` grows if it
    /// is too short, and its bytes past the block are left as they are. Fails as [`Blocks::put`] does.
    pub fn whole<'o>(&mut self, codec: Codec, packed: &[u8], size: u64, out: &'o mut Vec<u8>) -> Result<&'o [u8], Refused> {
        let end = self.put(codec, packed, size, 0..size, out, 0)?;
        Ok(&out[..end])
    }

    /// Decodes the block `packed` and writes the bytes `part` of it to `out` at offset `at`. Returns the offset where
    /// they end. `out` grows if it is too short, and its bytes past the end are left as they are.
    ///
    /// `size` is the block's decoded size. Fails with [`Refused::Corrupt`] if the codec could not pack that many bytes
    /// into `packed`, or if the block does not decode, and with [`Refused::Compression`] for a codec of Oodle's that is not read.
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

    /// Decodes `packed` into the whole of `out`. Fails with [`Refused::Corrupt`] if the block holds fewer bytes than
    /// that, or more; a longer Oodle block may pass. Fails with [`Refused::Compression`] for a codec of Oodle's that is not read.
    pub fn decode(&mut self, codec: Codec, packed: &[u8], out: &mut [u8]) -> Result<(), Refused> {
        let filled = match codec {
            Codec::Oodle => match self.kraken.get_or_insert_default().decode(packed, out) {
                Err(kraken::Refused::Codec(codec)) => return Err(Refused::Compression(format!("Oodle (codec {codec})"))),
                decoded => decoded.is_ok(),
            },
            Codec::Lz4 => lz4_block::decode(packed, out).is_ok(),
            Codec::Lzma => unpack_lzma(packed, out).is_some(),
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

fn unpack_lzma(packed: &[u8], out: &mut [u8]) -> Option<()> {
    let (&[properties, window @ ..], stream) = packed.split_first_chunk::<5>()?;
    // The decoder reserves the window that a block states, which can be far larger than the block.
    let window = u32::from_le_bytes(window).min(u32::try_from(out.len()).unwrap_or(u32::MAX));
    let mut lzma = LzmaReader::new_with_props(stream, out.len() as u64, properties, window, None).ok()?;
    lzma.set_relaxed_end_condition(false);
    lzma.read_exact(out).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use urtext_fixtures::Packing;

    const PACKED: [(Packing, Codec); 6] = [(Packing::Oodle, Codec::Oodle), (Packing::Lz4, Codec::Lz4), (Packing::Lzma, Codec::Lzma), (Packing::Zlib, Codec::Zlib), (Packing::Gzip, Codec::Gzip), (Packing::Zstd, Codec::Zstd)];

    #[test]
    fn a_block_of_each_codec_fills_the_room_it_was_said_to_and_no_larger() {
        let data: Vec<u8> = (0..70_000u32).map(|n| (n % 7_919 * (n / 97) % 61) as u8).collect();
        let mut blocks = Blocks::default();
        for (packing, codec) in PACKED.into_iter().chain(PACKED) {
            let packed = packing.pack(&data);
            assert_eq!(Codec::marked(&packed), (!matches!(codec, Codec::Lz4 | Codec::Lzma)).then_some(codec));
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
    fn a_block_of_an_older_codec_of_oodles_is_refused_by_its_number() {
        let older = [0x8C, 5, 0x07, 0xFF, 0xFF, 0x5A];
        assert_eq!(Blocks::default().decode(Codec::Oodle, &older, &mut [0; 9]), Err(Refused::Compression("Oodle (codec 5)".into())));
    }

    #[test]
    fn an_lzma_block_of_another_encoder_decodes_though_it_states_a_window_of_4_gb() {
        // Packed by liblzma, with an end mark.
        let packed = b"]\xff\xff\xff\xff\x00:\x1a\x08\xcevvh_\x9a\xf9\xf0N}\xce\xf83\xdeN\xfb\xea\xa3\x94^\x82\xfb\x92\x06\x18\x9d\xb3\x1c\x80\x98ek\xdf\xffM\x88\x00\x00";
        let mut out = [0; 52];
        assert_eq!(Blocks::default().decode(Codec::Lzma, packed, &mut out), Ok(()));
        assert_eq!(&out, b"the hat, the cap and the hat again: the hat, the cap");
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
    fn the_most_a_block_could_hold_is_never_under_what_one_byte_over_and_over_packs_to() {
        let data = vec![7; 1 << 20];
        for (packing, codec) in PACKED {
            assert!(codec.most(packing.pack(&data).len() as u64) >= data.len() as u64, "{codec:?}");
        }
    }
}
