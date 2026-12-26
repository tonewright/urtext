// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use urtext_blocks::{Blocks, Codec};
use urtext_cursor::Refused;

/// Shaders' code, decoded one block over another.
#[derive(Default)]
pub(super) struct Unpacked {
    blocks: Blocks,
    made: Vec<u8>,
}

impl Unpacked {
    /// The `size` bytes `packed` holds, which are its own where it is as long: the engine packs nothing that does not shrink.
    /// Refused, before room is made, where they are more than LZ4 could pack so: other codecs could say so few bytes hold
    /// gigabytes, and no code does.
    pub(super) fn of<'b>(&'b mut self, packed: &'b [u8], size: u32) -> Result<&'b [u8], Refused> {
        if packed.len() == size as usize {
            return Ok(packed);
        }
        if u64::from(size) > Codec::Lz4.most(packed.len() as u64) {
            return Err(Refused::Layout("a shader's size"));
        }
        // A library does not say which codec its game was cooked to use: LZ4, which has no mark, is Unreal 4's own choice.
        let filled = match Codec::marked(packed) {
            Some(codec) => self.fill(codec, packed, size).or_else(|_| self.fill(Codec::Lz4, packed, size)),
            None => self.fill(Codec::Lz4, packed, size),
        };
        filled.map(|end| &self.made[..end])
    }

    fn fill(&mut self, codec: Codec, packed: &[u8], size: u32) -> Result<usize, Refused> {
        self.blocks.put(codec, packed, size.into(), 0..size.into(), &mut self.made, 0)
    }
}
