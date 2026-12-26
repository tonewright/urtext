// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! One LZ4 block decoded into its bytes, refused where it is malformed: the block alone, with no frame around it.

#![warn(missing_debug_implementations)]

use std::fmt;

/// A block that is not one LZ4 wrote, or does not hold as many bytes as it was said to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Corrupt;

impl fmt::Display for Corrupt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("an LZ4 block does not decode")
    }
}

impl std::error::Error for Corrupt {}

const WIDE: usize = 16;

fn length(src: &[u8], at: &mut usize, token: u8) -> Result<usize, Corrupt> {
    let mut n = token as usize;
    if n == 15 {
        loop {
            let more = *src.get(*at).ok_or(Corrupt)?;
            *at += 1;
            n = n.checked_add(more as usize).ok_or(Corrupt)?;
            if more != 255 {
                break;
            }
        }
    }
    Ok(n)
}

/// The most bytes a block of `len` bytes could hold, so no room is made for more.
pub fn most(len: u64) -> u64 {
    len.saturating_mul(255).saturating_add(16)
}

/// Decodes `src` into the whole of `out`, refused where the block holds fewer bytes or more.
pub fn decode(src: &[u8], out: &mut [u8]) -> Result<(), Corrupt> {
    let (mut at, mut made) = (0, 0);
    while let Some(&token) = src.get(at) {
        at += 1;
        let literals = length(src, &mut at, token >> 4)?;
        // Most runs are short, and a copy of a known length costs no call.
        match (src.get(at..).and_then(|src| src.first_chunk::<WIDE>()), out[made..].first_chunk_mut::<WIDE>()) {
            (Some(from), Some(to)) if literals <= WIDE => *to = *from,
            _ => {
                let from = at.checked_add(literals).and_then(|end| src.get(at..end)).ok_or(Corrupt)?;
                out[made..].get_mut(..literals).ok_or(Corrupt)?.copy_from_slice(from);
            }
        }
        (at, made) = (at + literals, made + literals);
        if at == src.len() {
            break;
        }
        let back = src.get(at..at + 2).ok_or(Corrupt)?;
        let back = back[0] as usize | (back[1] as usize) << 8;
        at += 2;
        let run = length(src, &mut at, token & 15)? + 4;
        let from = made.checked_sub(back).filter(|_| back > 0).ok_or(Corrupt)?;
        if run > out.len() - made {
            return Err(Corrupt);
        }
        if back >= WIDE && run <= WIDE && out.len() - made >= WIDE {
            out.copy_within(from..from + WIDE, made);
        } else {
            // Each copy doubles what repeats.
            let mut copied = 0;
            while copied < run {
                let some = (back + copied).min(run - copied);
                out.copy_within(from..from + some, made + copied);
                copied += some;
            }
        }
        made += run;
    }
    match made == out.len() {
        true => Ok(()),
        false => Err(Corrupt),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_block_decodes_runs_matches_and_long_lengths_and_refuses_what_does_not_add_up() {
        let block = |src: &[u8], size| {
            let mut out = vec![0xa5; size];
            decode(src, &mut out).map(|()| out)
        };
        assert_eq!(block(&[0x32, b'a', b'b', b'c', 3, 0], 9), Ok(b"abcabcabc".to_vec()));
        assert_eq!(block(&[0x3f, b'a', b'b', b'c', 3, 0, 5], 27), Ok(b"abc".repeat(9)));
        let long: Vec<u8> = (0..300).map(|i| i as u8).collect();
        assert_eq!(block(&[&[0xf0, 255, 30][..], &long].concat(), 300), Ok(long.clone()));
        let far = [&[0xf2, 5][..], &long[..20], &[20, 0, 0xf0, 0], &long[..15]].concat();
        assert_eq!(block(&far, 41), Ok([&long[..20], &long[..6], &long[..15]].concat()));
        assert_eq!(block(&[0x32, b'a', b'b', b'c', 9, 0], 9), Err(Corrupt));
        assert_eq!(block(&[0x32, b'a', b'b', b'c', 0, 0], 9), Err(Corrupt));
        assert_eq!(block(&[0x30, b'a', b'b', b'c'], 9), Err(Corrupt));
        assert_eq!(block(&[0x30, b'a'], 1), Err(Corrupt));
        assert_eq!(block(&[0x80, b'a', b'b', b'c', b'd', b'e', b'f', b'g', b'h', 8, 0], 12), Ok(b"abcdefghabcd".to_vec()));
        assert!(most(273) >= 65_536);
    }
}
