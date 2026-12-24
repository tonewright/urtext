// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! One LZ4 block decoded into its bytes, refused where it is malformed: the block alone, with no frame around it.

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

/// Decodes `src` into `out`, which holds the block's `size` bytes after.
pub fn decode(src: &[u8], size: usize, out: &mut Vec<u8>) -> Result<(), Corrupt> {
    if size > src.len().saturating_mul(255).saturating_add(16) {
        return Err(Corrupt);
    }
    out.clear();
    out.try_reserve_exact(size).map_err(|_| Corrupt)?;
    let mut at = 0;
    while at < src.len() {
        let token = src[at];
        at += 1;
        let literals = length(src, &mut at, token >> 4)?;
        let end = at.checked_add(literals).filter(|&end| end <= src.len() && out.len() + literals <= size).ok_or(Corrupt)?;
        out.extend_from_slice(&src[at..end]);
        at = end;
        if at == src.len() {
            break;
        }
        let back = src.get(at..at + 2).ok_or(Corrupt)?;
        let back = back[0] as usize | (back[1] as usize) << 8;
        at += 2;
        let run = length(src, &mut at, token & 15)? + 4;
        let from = out.len().checked_sub(back).filter(|_| back > 0 && out.len() + run <= size).ok_or(Corrupt)?;
        if back >= run {
            out.extend_from_within(from..from + run);
        } else {
            for k in 0..run {
                out.push(out[from + k]);
            }
        }
    }
    match out.len() == size {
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
            let mut out = Vec::new();
            decode(src, size, &mut out).map(|()| out)
        };
        assert_eq!(block(&[0x32, b'a', b'b', b'c', 3, 0], 9), Ok(b"abcabcabc".to_vec()));
        let long: Vec<u8> = (0..300).map(|i| i as u8).collect();
        assert_eq!(block(&[&[0xf0, 255, 30][..], &long].concat(), 300), Ok(long));
        assert_eq!(block(&[0x32, b'a', b'b', b'c', 9, 0], 9), Err(Corrupt));
        assert_eq!(block(&[0x32, b'a', b'b', b'c', 0, 0], 9), Err(Corrupt));
        assert_eq!(block(&[0x30, b'a', b'b', b'c'], 9), Err(Corrupt));
        assert_eq!(block(&[0x30, b'a'], 1), Err(Corrupt));
        assert_eq!(block(&[0x80, b'a', b'b', b'c', b'd', b'e', b'f', b'g', b'h', 8, 0], 12), Ok(b"abcdefghabcd".to_vec()));
        assert_eq!(block(&[0x10, b'a'], 1_000_000), Err(Corrupt));
    }
}
