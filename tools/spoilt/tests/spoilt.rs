// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Runs every reader over thousands of spoilt files.

use spoilt::{seeds, READERS};

const SPOILT: usize = 8_000;
// Most kinds of file state their counts and offsets in these first bytes.
const HEAD: usize = 256;

#[test]
fn a_spoilt_file_is_read_or_refused_by_its_reader_and_never_panics() {
    std::thread::scope(|threads| {
        for (name, reader) in READERS {
            threads.spawn(move || {
                let seeds = seeds(name);
                for seed in &seeds {
                    assert!(reader(seed), "a seed of {name}");
                    spoiling::each(seed, HEAD, SPOILT / seeds.len(), |bytes| _ = reader(bytes));
                }
            });
        }
    });
}
