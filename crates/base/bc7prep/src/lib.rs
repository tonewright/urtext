// SPDX-FileCopyrightText: the authors of CUE4Parse
// SPDX-FileCopyrightText: 2026 stringwright, changed
// SPDX-License-Identifier: GPL-3.0-or-later

//! Undoes Oodle Texture's BC7Prep, which rearranges a texture level's BC7 blocks so that they compress better.
//!
//! BC7Prep groups the blocks by BC7 mode, splits the fields of each mode into runs, and stores the mode of every block
//! in four bits. This is a port to Rust of CUE4Parse's decoder (Apache-2.0, `LICENSE-APACHE`), checked against it on
//! synthetic payloads. They differ in mode 7 with the switched colour space, where CUE4Parse loses two of the p-bits.

#![warn(missing_debug_implementations)]

mod bits;
mod modes;

/// The number of modes a [`Header`] counts: the eight of BC7, blocks copied whole, and blocks of one colour.
pub const MODES: usize = 10;

const SIZES: [usize; MODES] = [16, 16, 16, 16, 16, 16, 16, 16, 16, 4];
const SPLIT: [usize; MODES] = [8, 8, 12, 12, 6, 8, 8, 12, 0, 0];
const SWITCH_COLOURSPACE: u32 = 1 << 16;

/// The BC7Prep header of a texture level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Header {
    /// The number of blocks of each mode.
    pub modes: [u32; MODES],
    /// Oodle Texture's flags: bit `n` if the fields of mode `n` are split into two runs, bit 16 if the colour space is
    /// switched.
    pub flags: u32,
}

impl Header {
    /// The number of blocks in the level.
    pub fn blocks(&self) -> usize {
        self.modes.iter().map(|&n| n as usize).sum()
    }

    // The blocks of each mode, then four bits for each block.
    pub(crate) fn payload_len(&self) -> usize {
        self.modes.iter().zip(SIZES).map(|(&n, size)| n as usize * size).sum::<usize>() + self.blocks().div_ceil(2)
    }

    /// Whether the header counts any blocks. If it counts none, the level is stored as plain BC7 blocks.
    pub fn rearranged(&self) -> bool {
        self.modes.iter().any(|&n| n != 0)
    }
}

/// The reason a payload was not decoded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Refused {
    /// The payload is shorter than its header states.
    Short,
    /// The modes stored in the payload do not match the counts in the header.
    Counts,
}

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Refused::Short => "the payload ends before its header says",
            Refused::Counts => "the payload's modes are not its header's",
        })
    }
}

impl std::error::Error for Refused {}

/// Decodes payloads. It keeps its buffers, so reuse one for every level.
#[derive(Debug, Default)]
pub struct Decoder {
    lists: [Vec<u32>; MODES],
}

impl Decoder {
    /// Restores the BC7 blocks of `payload` into `out`, replacing what it held. `out` is unchanged if this fails.
    ///
    /// Call it only for a level that is [rearranged](Header::rearranged): a header that counts no blocks gives none.
    pub fn decode(&mut self, header: &Header, payload: &[u8], out: &mut Vec<u8>) -> Result<(), Refused> {
        if payload.len() < header.payload_len() {
            return Err(Refused::Short);
        }
        let blocks = header.blocks();
        let mut at = [0usize; MODES + 1];
        for mode in 0..MODES {
            at[mode + 1] = at[mode] + header.modes[mode] as usize * SIZES[mode];
        }
        for list in &mut self.lists {
            list.clear();
        }
        for block in 0..blocks {
            let byte = payload[at[MODES] + block / 2];
            let mode = if block % 2 == 0 { byte & 0xf } else { byte >> 4 } as usize;
            if mode < MODES {
                self.lists[mode].push(block as u32);
            }
        }
        if self.lists.iter().zip(header.modes).any(|(list, n)| list.len() != n as usize) {
            return Err(Refused::Counts);
        }
        out.resize(blocks * 16, 0);
        let switched = header.flags & SWITCH_COLOURSPACE != 0;
        for mode in 0..MODES {
            let (first, n) = (at[mode], header.modes[mode] as usize);
            let (stride0, stride1, second) = match header.flags & (1 << mode) != 0 {
                true => (SPLIT[mode], SIZES[mode] - SPLIT[mode], first + SPLIT[mode] * n),
                false => (SIZES[mode], SIZES[mode], first + SPLIT[mode]),
            };
            let list = &self.lists[mode];
            match mode {
                8 => {
                    for (i, &block) in list.iter().enumerate() {
                        let block = block as usize * 16;
                        out[block..block + 16].copy_from_slice(&payload[first + i * 16..first + i * 16 + 16]);
                    }
                }
                9 => modes::solid(out, payload, first, list, switched),
                _ => modes::run(mode, out, payload, list, (first, stride0), (second, stride1), switched),
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
