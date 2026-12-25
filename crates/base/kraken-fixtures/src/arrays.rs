// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::bits::{facing, High};
use crate::stream;

/// A stream of kind 5 gathered from `files`, each a stream: every one of `picks` takes that many of the next bytes of
/// the file it numbers, and together they take each file whole. The lengths' sizes lie in the picks' own bytes where
/// `narrow`, which holds 15 files, and beside them otherwise.
pub fn arrays(files: &[Vec<u8>], picks: &[(usize, u32)], narrow: bool) -> Vec<u8> {
    stream(5, &gathered(files, &[picks], narrow), picks.iter().map(|&(_, len)| len as usize).sum())
}

/// Several streams gathered as [`arrays`] gathers one, each of `outs` the picks of one.
pub fn gathered(files: &[Vec<u8>], outs: &[&[(usize, u32)]], narrow: bool) -> Vec<u8> {
    let mut packed = vec![0x80 | files.len() as u8];
    files.iter().for_each(|file| packed.extend(file));
    // Each out ends in a pick of no file, which has a length only where the two share a byte.
    let ended: Vec<(u8, u32)> = outs.iter().flat_map(|picks| picks.iter().map(|&(file, len)| (file as u8 + 1, len)).chain([(0, 1)])).collect();
    let sized = || ended.iter().filter(|&&(source, _)| narrow || source != 0).map(|&(_, len)| len);
    let mut facing_bits = [High::default(), High::default()];
    for (n, len) in sized().enumerate() {
        facing_bits[n % 2].put(len - (1 << len.ilog2()), len.ilog2());
    }
    let [ahead, behind] = facing_bits.map(High::bytes);
    let lengths = facing(ahead, behind);
    packed.extend((lengths.len() as u16 | if narrow { 0x8000 } else { 0 }).to_le_bytes());
    if narrow {
        packed.extend(stream(0, &ended.iter().map(|&(source, len)| source | (len.ilog2() as u8) << 4).collect::<Vec<_>>(), 0));
    } else {
        packed.extend(stream(0, &ended.iter().map(|&(source, _)| source).collect::<Vec<_>>(), 0));
        packed.extend(stream(0, &sized().map(|len| len.ilog2() as u8).collect::<Vec<_>>(), 0));
    }
    packed.extend(lengths);
    packed
}
