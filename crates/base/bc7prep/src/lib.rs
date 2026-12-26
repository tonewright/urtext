// SPDX-FileCopyrightText: the authors of CUE4Parse
// SPDX-FileCopyrightText: 2026 stringwright, changed
// SPDX-License-Identifier: GPL-3.0-or-later

//! Oodle Texture's BC7Prep undone. BC7Prep stores a level's BC7 blocks grouped by mode, each mode's fields split into
//! runs that compress better, and a nibble a block saying its mode; undoing it gives the blocks exactly. A port of
//! CUE4Parse's decoder (Apache-2.0, `LICENSE-APACHE`), rewritten in Rust and checked against it on synthetic payloads
//! but for mode 7's p-bits in the switched colour space, which it truncates.

#![warn(missing_debug_implementations)]

mod bits;
mod modes;

/// The ten modes a payload's header counts: BC7's eight, a block copied whole, and a solid colour.
pub const MODES: usize = 10;

const SIZES: [usize; MODES] = [16, 16, 16, 16, 16, 16, 16, 16, 16, 4];
const SPLIT: [usize; MODES] = [8, 8, 12, 12, 6, 8, 8, 12, 0, 0];
const SWITCH_COLOURSPACE: u32 = 1 << 16;

/// What a level's header states: the blocks of each mode, and the flags Oodle Texture encoded it with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Header {
    /// The blocks of each mode, in mode order.
    pub modes: [u32; MODES],
    /// Oodle Texture's flags: a bit a mode whose fields are split into two runs, and the colour space switched.
    pub flags: u32,
}

impl Header {
    /// The blocks the level holds.
    pub fn blocks(&self) -> usize {
        self.modes.iter().map(|&n| n as usize).sum()
    }

    /// The bytes its payload holds: each mode's blocks, then a nibble a block.
    pub fn payload_len(&self) -> usize {
        self.modes.iter().zip(SIZES).map(|(&n, size)| n as usize * size).sum::<usize>() + self.blocks().div_ceil(2)
    }

    /// Whether the header stores any block rearranged; a level without is stored as its blocks.
    pub fn rearranged(&self) -> bool {
        self.modes.iter().any(|&n| n != 0)
    }
}

/// Why a payload was not undone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    /// The payload is shorter than its header says.
    Short,
    /// The nibbles name a mode a different number of times than the header counts.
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

/// Undoes payloads, its lists of block numbers by mode kept from one level to the next.
#[derive(Debug, Default)]
pub struct Decoder {
    lists: [Vec<u32>; MODES],
}

impl Decoder {
    /// The BC7 blocks `payload` holds under `header`, written to `out`, which is cleared first.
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
        if out.len() < blocks * 16 {
            out.resize(blocks * 16, 0);
        }
        out.truncate(blocks * 16);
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
