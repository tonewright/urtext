// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;
use kraken_fixtures::{quantum_of, Written, LEVIATHAN, MERMAID};

fn samples() -> Vec<(Vec<u8>, usize)> {
    let mut nested = vec![2];
    nested.extend(stream(0, b"hello", 0));
    nested.extend(stream(3, b"z", 30));
    let leviathans = Written::ALL.map(|written| leviathan::short(written, matches!(written, Written::Less | Written::Leading | Written::Predicted)).block().expect("matches inside the block"));
    let mut samples = vec![
        (mermaid::short(false).block(), 220),
        (mermaid::short(true).packed(&packed(false), true), 220),
        (lz::short(false).block(), 53),
        (lz::short(true).block(), 53),
        (quantum(&stream(3, &[0, b'x', b'a', b'b', 0xFD, 0x01], 17)), 17),
        (quantum(&stream(2, &[0x00, 0x69, 0x40], 50)), 50),
        (quantum(&stream(5, &nested, 35)), 35),
        (vec![0x8C, KRAKEN, 0x07, 0xFF, 0xFF, 0x5A], 300),
    ];
    samples.extend(leviathans.map(|(want, block)| (block, want.len())));
    samples
}

struct Noise(u64);

impl Noise {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}

#[test]
fn a_block_of_an_older_oodle_format_is_refused() {
    for codec in [0, 2, 5, 11, 13] {
        let src = kraken_fixtures::quantum_of(codec, &stream(3, &[0x41], 20));
        assert_eq!(decoded(&src, 20), Err(Corrupt("block header, of no codec known,")));
    }
}

#[test]
fn every_cut_of_a_block_is_refused() {
    for (src, len) in samples() {
        assert!(decoded(&src, len).is_ok());
        for cut in 0..src.len() {
            assert!(decoded(&src[..cut], len).is_err(), "{cut} of {}", src.len());
        }
    }
}

#[test]
fn corrupt_and_random_blocks_decode_or_are_refused_without_panicking() {
    let mut decoder = Decoder::default();
    let mut out = Vec::new();
    let mut run = |src: &[u8], len: usize| {
        out.clear();
        out.resize(len + 64, 0xc3);
        if let Ok(made) = decoder.decode(src, &mut out[..len]) {
            assert_eq!(made, len);
        }
        assert!(out[len..].iter().all(|&byte| byte == 0xc3), "written past the end");
    };
    let mut noise = Noise(0x9E37_79B9_7F4A_7C15);
    for (src, len) in samples() {
        for at in 0..src.len() {
            for flip in [0x01, 0x10, 0x80, 0xFF] {
                let mut bad = src.clone();
                bad[at] ^= flip;
                run(&bad, len);
            }
            let mut bad = src.clone();
            bad[at] = noise.next() as u8;
            run(&bad, len + (noise.next() % 64) as usize);
        }
    }
    for _ in 0..20_000 {
        let len = 1 + (noise.next() % 3000) as usize;
        let body: Vec<u8> = (0..(noise.next() % 600) as usize + 8).map(|_| noise.next() as u8).collect();
        let (codec, mode) = ([KRAKEN, MERMAID, LEVIATHAN][(noise.next() % 3) as usize], (noise.next() % 6) as u8);
        let mut payload = if noise.next().is_multiple_of(2) { chunk(mode, &body) } else { body };
        payload.truncate(len.saturating_sub(1).max(1));
        run(&quantum_of(codec, &payload), len);
    }
}
