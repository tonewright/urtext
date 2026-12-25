// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::bits::{facing, High};
use crate::stream;

/// A stream of kind 5 gathered from `files`, each a stream: every one of `picks` takes that many of the next bytes of
/// the file it numbers, and together they take each file whole. The lengths' sizes lie in the picks' own bytes where
/// `narrow`, which holds 15 files, and beside them otherwise.
pub fn arrays(files: &[Vec<u8>], picks: &[(usize, u32)], narrow: bool) -> Vec<u8> {
    let mut packed = vec![0x80 | files.len() as u8];
    files.iter().for_each(|file| packed.extend(file));
    let sizes: Vec<u8> = picks.iter().map(|(_, len)| len.ilog2() as u8).collect();
    let sources = picks.iter().map(|&(file, _)| file as u8 + 1);
    let mut facing_bits = [High::default(), High::default()];
    let last = narrow.then_some(1);
    for (n, len) in picks.iter().map(|&(_, len)| len).chain(last).enumerate() {
        facing_bits[n % 2].put(len - (1 << len.ilog2()), len.ilog2());
    }
    let [ahead, behind] = facing_bits.map(High::bytes);
    let lengths = facing(ahead, behind);
    packed.extend((lengths.len() as u16 | if narrow { 0x8000 } else { 0 }).to_le_bytes());
    if narrow {
        let index: Vec<u8> = sources.zip(&sizes).map(|(source, size)| source | size << 4).chain([0]).collect();
        packed.extend(stream(0, &index, 0));
    } else {
        packed.extend(stream(0, &sources.chain([0]).collect::<Vec<_>>(), 0));
        packed.extend(stream(0, &sizes, 0));
    }
    packed.extend(lengths);
    stream(5, &packed, picks.iter().map(|&(_, len)| len as usize).sum())
}
