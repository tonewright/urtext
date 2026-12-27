// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt;

/// Sixteen bytes by which the engine tells type trees, or scripts, apart.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Hash128(pub [u8; 16]);

impl fmt::Debug for Hash128 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.iter().try_for_each(|byte| write!(f, "{byte:02x}"))
    }
}

// MD4, the digest by which the engine tells type trees apart. It protects nothing here.
pub(crate) struct Digest {
    state: [u32; 4],
    // What is added since the last whole block.
    held: [u8; 64],
    len: usize,
}

impl Digest {
    pub(crate) fn new() -> Digest {
        Digest { state: [0x67452301, 0xefcdab89, 0x98badcfe, 0x10325476], held: [0; 64], len: 0 }
    }

    pub(crate) fn add(&mut self, mut bytes: &[u8]) {
        while !bytes.is_empty() {
            let at = self.len % 64;
            let (now, later) = bytes.split_at(bytes.len().min(64 - at));
            self.held[at..at + now.len()].copy_from_slice(now);
            self.len += now.len();
            if self.len.is_multiple_of(64) {
                mix(&mut self.state, &self.held);
            }
            bytes = later;
        }
    }

    pub(crate) fn end(mut self) -> Hash128 {
        let bits = self.len as u64 * 8;
        self.add(&[0x80]);
        self.add(&[0; 64][..(64 + 56 - self.len % 64) % 64]);
        self.add(&bits.to_le_bytes());
        Hash128(*self.state.map(u32::to_le_bytes).as_flattened().first_chunk().expect("is 16 bytes"))
    }
}

fn mix(state: &mut [u32; 4], block: &[u8; 64]) {
    const ORDERS: [[usize; 16]; 3] = [
        [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15],
        [0, 4, 8, 12, 1, 5, 9, 13, 2, 6, 10, 14, 3, 7, 11, 15],
        [0, 8, 4, 12, 2, 10, 6, 14, 1, 9, 5, 13, 3, 11, 7, 15],
    ];
    const TURNS: [[u32; 4]; 3] = [[3, 7, 11, 19], [3, 5, 9, 13], [3, 9, 11, 15]];
    let words: [u32; 16] = std::array::from_fn(|n| u32::from_le_bytes(block.as_chunks().0[n]));
    let [mut a, mut b, mut c, mut d] = *state;
    for round in 0..3 {
        for (n, &word) in ORDERS[round].iter().enumerate() {
            let mixed = match round {
                0 => b & c | !b & d,
                1 => (b & c | b & d | c & d).wrapping_add(0x5a827999),
                _ => (b ^ c ^ d).wrapping_add(0x6ed9eba1),
            };
            let next = a.wrapping_add(mixed).wrapping_add(words[word]).rotate_left(TURNS[round][n % 4]);
            (a, b, c, d) = (d, next, b, c);
        }
    }
    for (held, new) in state.iter_mut().zip([a, b, c, d]) {
        *held = held.wrapping_add(new);
    }
}

#[cfg(test)]
mod tests {
    use super::Digest;

    #[test]
    fn the_examples_of_rfc_1320_have_its_digests() {
        let letters = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";
        let examples = [
            ("", "31d6cfe0d16ae931b73c59d7e0c089c0"),
            ("abc", "a448017aaf21d8525fc10ae87aa6729d"),
            (letters, "043f8582f241db351ce627e153e7f0e4"),
            (&"1234567890".repeat(8), "e33b4ddc9c38f2199c3e7b164fcc0536"),
        ];
        for (text, digits) in examples {
            for part in [1, 7, 100] {
                let mut digest = Digest::new();
                text.as_bytes().chunks(part).for_each(|bytes| digest.add(bytes));
                assert_eq!(format!("{:?}", digest.end()), digits);
            }
        }
    }
}
