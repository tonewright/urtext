// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The compressed blocks Unreal Engine cuts a file into, decoded by the codec their container names.

use urtext_cursor::Refused;
use zlib_rs::{decompress_slice, Inflate, InflateConfig, InflateFlush, ReturnCode, Status};
use zstd_safe::DCtx;

const WINDOW: u8 = 15;
const GZIP: i32 = 16;

/// A codec a container's blocks are in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Codec {
    /// Oodle's, of whose codecs Kraken alone is decoded.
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

/// What decodes blocks, keeping each codec's state from one to the next: one a worker.
#[derive(Default)]
pub struct Blocks {
    kraken: kraken::Decoder,
    zlib: Option<Inflate>,
    zstd: Option<DCtx<'static>>,
}

impl Blocks {
    /// Decodes `packed` into the whole of `out`, refused where it holds fewer bytes or, in any codec but Oodle's,
    /// more.
    pub fn decode(&mut self, codec: Codec, packed: &[u8], out: &mut [u8]) -> Result<(), Refused> {
        let filled = match codec {
            Codec::Oodle => self.kraken.decode(packed, out).is_ok_and(|made| made == out.len()),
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
            let under = if codec == Codec::Oodle { Ok(()) } else { Err(Refused::Corrupt) };
            for (size, read) in [(data.len(), Ok(())), (data.len() + 1, Err(Refused::Corrupt)), (data.len() - 1, under)] {
                let mut out = vec![0xa5; size];
                assert_eq!(blocks.decode(codec, &packed, &mut out), read, "{codec:?} in {size}");
                assert!(read.is_err() || out == data[..size]);
            }
            assert_eq!(blocks.decode(codec, &packed[..packed.len() / 2], &mut vec![0; data.len()]), Err(Refused::Corrupt), "{codec:?} cut");
        }
        assert_eq!(Codec::named("Custom"), None);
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
