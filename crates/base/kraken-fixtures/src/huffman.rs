// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::bits::{facing, High};
use crate::stream;

// The table states the number of its symbols in eight bits.
const MOST_SYMBOLS: usize = 255;

struct Code {
    len: u32,
    bits: u32,
}

/// Returns `bytes` as [`huffman`] writes them, or as a stored stream if it returns `None`.
pub fn coded(bytes: &[u8], halves: bool) -> Vec<u8> {
    huffman(bytes, halves).unwrap_or_else(|| stream(0, bytes, 0))
}

/// Returns `bytes` as a Huffman stream whose table states each symbol, with codes as nearly of one length as possible.
/// It is written as three streams, or as two halves of three if `halves` is set.
///
/// Returns `None` for no bytes, for more than 255 different ones, or if the stream would not be shorter than `bytes`,
/// which the format cannot express.
pub fn huffman(bytes: &[u8], halves: bool) -> Option<Vec<u8>> {
    let mut symbols = bytes.to_vec();
    symbols.sort_unstable();
    symbols.dedup();
    if symbols.is_empty() || symbols.len() > MOST_SYMBOLS {
        return None;
    }
    let mut head = High::default();
    head.put(0, 2);
    head.put(symbols.len() as u32, 8);
    if let [only] = symbols[..] {
        head.put(u32::from(only), 8);
        let packed = head.bytes();
        return (packed.len() < bytes.len()).then(|| stream(2, &packed, bytes.len()));
    }
    let longest = (symbols.len() - 1).ilog2() + 1;
    let short = (1usize << longest) - symbols.len();
    head.put(3, 3);
    let mut codes: Vec<Code> = (0..256).map(|_| Code { len: 0, bits: 0 }).collect();
    let mut slot = 0;
    for (n, &symbol) in symbols.iter().enumerate() {
        let len = if n < short { longest - 1 } else { longest };
        head.put(u32::from(symbol), 8);
        head.put(len - 1, 3);
        codes[usize::from(symbol)] = Code { len, bits: slot >> (longest - len) };
        slot += 1 << (longest - len);
    }
    let mut packed = head.bytes();
    if halves {
        let (first, second) = bytes.split_at(bytes.len().div_ceil(2));
        let first = three(first, &codes);
        packed.extend_from_slice(&(first.len() as u32).to_le_bytes()[..3]);
        packed.extend(first);
        packed.extend(three(second, &codes));
    } else {
        packed.extend(three(bytes, &codes));
    }
    (packed.len() < bytes.len()).then(|| stream(if halves { 4 } else { 2 }, &packed, bytes.len()))
}

fn three(bytes: &[u8], codes: &[Code]) -> Vec<u8> {
    let part = |from: usize| {
        let (mut out, mut held) = (Vec::new(), 0);
        for &byte in bytes.iter().skip(from).step_by(3) {
            let code = &codes[usize::from(byte)];
            for n in (0..code.len).rev() {
                if held == 0 {
                    out.push(0u8);
                }
                *out.last_mut().expect("a byte") |= ((code.bits >> n & 1) as u8) << held;
                held = (held + 1) % 8;
            }
        }
        out
    };
    let (ahead, behind, middle) = (part(0), part(1), part(2));
    [&(ahead.len() as u16).to_le_bytes()[..], &ahead, &facing(middle, behind)].concat()
}
