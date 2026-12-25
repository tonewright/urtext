// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use spoilt::{seeds, READERS};

const SPOILT: usize = 8_000;

struct Noise(u64);

impl Noise {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }

    fn spoil(&mut self, bytes: &mut Vec<u8>) {
        for _ in 0..=self.below(3) {
            let (at, value) = (self.below(bytes.len()), [0, 1, 0x7f, 0x80, 0xff, self.below(256) as u8][self.below(6)]);
            let run = [1, 1, 4, 8][self.below(4)].min(bytes.len() - at);
            bytes[at..at + run].fill(value);
        }
        if self.below(8) == 0 {
            bytes.truncate(self.below(bytes.len()) + 1);
        }
    }
}

#[test]
fn a_spoilt_file_is_read_or_refused_by_its_reader_and_never_panics() {
    let mut noise = Noise(0x9e37_79b9_7f4a_7c15);
    for (name, reader) in READERS {
        let seeds = seeds(name);
        for seed in &seeds {
            assert!(reader(seed), "a seed of {name}");
            for _ in 0..SPOILT / seeds.len() {
                let mut bytes = seed.clone();
                noise.spoil(&mut bytes);
                reader(&bytes);
            }
        }
    }
}
