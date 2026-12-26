// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use urtext_mounted::{archives, All, Mounted};
use urtext_pak::{PakDepartures, Extractor, Keys, Pak};
use urtext_unreal_fixtures::KEY;

use crate::game::{packages, MOST_READ};

const REORDERED: PakDepartures = PakDepartures { version: Some(12), bits_reordered: true, partly_encrypted: true, size_first: true };

/// Runs the reader of paks. The input is one byte, whose first bit says that entries are reordered, then the pak. Part
/// of a file must be the same part of the whole.
pub fn pak(input: &[u8]) -> bool {
    let Some((&flags, bytes)) = input.split_first() else { return false };
    let departures = if flags & 1 == 0 { PakDepartures::STOCK } else { REORDERED };
    let (bytes, keys) = (bytes.to_vec(), Keys::from_iter([KEY]));
    let Ok(pak) = Pak::open(&bytes, &keys, departures, &All) else { return false };
    _ = (pak.guid(), pak.deleted().count(), pak.paths().count());
    let (mut extractor, mut whole, mut part) = (Extractor::default(), Vec::new(), Vec::new());
    for n in 0..pak.len().min(64) {
        let Ok(entry) = pak.entry(n) else { continue };
        let ranged = extractor.read_range(&pak, &bytes, &entry, 3, 9, &mut part);
        if entry.size() <= MOST_READ && extractor.read(&pak, &bytes, &entry, &mut whole).is_ok() {
            assert_eq!(whole.len() as u64, entry.size());
            assert!(ranged.is_err() == (whole.len() < 12) && (ranged.is_err() || part == whole[3..12]));
        }
    }
    let mut mounted = Mounted::default();
    let archive = archives([("a.pak".to_string(), bytes)]).remove(0);
    archive.open(&keys, departures, &All).unwrap_or_else(|why| panic!("{why}"));
    mounted.mount(archive);
    packages(mounted, flags & 1 != 0);
    true
}
