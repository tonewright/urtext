// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The fuzzer starts from files that every reader accepts.

use spoilt::{seeds, READERS};

#[test]
fn every_seed_is_accepted_by_its_reader() {
    for (name, reader) in READERS {
        for (n, seed) in seeds(name).iter().enumerate() {
            assert!(reader(seed), "seed {n} of {name}");
        }
    }
}
