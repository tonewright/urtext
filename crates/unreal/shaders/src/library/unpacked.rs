// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use urtext_blocks::{Blocks, Codec};
use urtext_cursor::Refused;

#[derive(Default)]
pub(super) struct Unpacked {
    blocks: Blocks,
    made: Vec<u8>,
}

impl Unpacked {
    // The engine stores a shader uncompressed if compression does not shrink it, so equal sizes mean uncompressed code.
    // A size that LZ4 could not reach is refused before room is made for it: other codecs could claim gigabytes in a
    // few bytes, which no shader has.
    pub(super) fn of<'b>(&'b mut self, packed: &'b [u8], size: u32) -> Result<&'b [u8], Refused> {
        if packed.len() == size as usize {
            return Ok(packed);
        }
        if u64::from(size) > Codec::Lz4.most(packed.len() as u64) {
            return Err(Refused::Malformed("a shader's size"));
        }
        // A library does not state its codec. LZ4, which has no mark, is what Unreal 4 chooses by default.
        let filled = match Codec::marked(packed) {
            Some(codec) => self.fill(codec, packed, size).or_else(|_| self.fill(Codec::Lz4, packed, size)),
            None => self.fill(Codec::Lz4, packed, size),
        };
        filled.map(|()| &self.made[..size as usize])
    }

    fn fill(&mut self, codec: Codec, packed: &[u8], size: u32) -> Result<(), Refused> {
        self.blocks.whole(codec, packed, size.into(), &mut self.made).map(|_| ())
    }
}
