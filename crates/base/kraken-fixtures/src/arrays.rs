// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::bits::{facing, High};
use crate::stream;

/// Returns an entropy stream of kind 5 that interleaves `files`, which are entropy streams too. Each of `picks` is the
/// number of a file and how many of its next bytes to take; together they must use up every file. `narrow` stores the
/// size of each length in the pick's own byte, which allows at most 15 files.
pub fn arrays(files: &[Vec<u8>], picks: &[(usize, u32)], narrow: bool) -> Vec<u8> {
    stream(5, &gathered(files, &[picks], narrow), picks.iter().map(|&(_, len)| len as usize).sum())
}

/// Returns the bytes of several streams interleaved as [`arrays`] does for one. `outs` holds the picks of each stream.
pub fn gathered(files: &[Vec<u8>], outs: &[&[(usize, u32)]], narrow: bool) -> Vec<u8> {
    let mut packed = vec![0x80 | files.len() as u8];
    files.iter().for_each(|file| packed.extend(file));
    // Each stream ends with a pick of file 0, which has a length only if picks and sizes share a byte.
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
