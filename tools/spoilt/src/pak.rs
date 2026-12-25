// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use urtext_packages::Ranges;
use urtext_mounted::{archives, Mounted, Reader};
use urtext_pak::{PakDepartures, Extractor, Keys, Pak};
use urtext_unreal_fixtures::KEY;

use crate::game::packages;

const REORDERED: PakDepartures = PakDepartures { version: Some(12), bits_reordered: true, partly_encrypted: true, size_first: true };
const MOST_READ: u64 = 1 << 20;

/// The reader of paks: a byte saying whether its entries are reordered, then the pak, its key that of the fixtures. A
/// range of an entry is what the whole holds there.
pub fn pak(input: &[u8]) -> bool {
    let Some((&flags, bytes)) = input.split_first() else { return false };
    let departures = if flags & 1 == 0 { PakDepartures::STOCK } else { REORDERED };
    let (bytes, keys) = (bytes.to_vec(), Keys::from_iter([KEY]));
    let Ok(pak) = Pak::open(&bytes, &keys, departures, &|_: &str| true) else { return false };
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
    let (mut mounted, mut reader) = (Mounted::default(), Reader::default());
    let archive = archives([("a.pak".to_string(), bytes)]).remove(0);
    archive.open(&keys, departures, &|_: &str| true).unwrap_or_else(|why| panic!("{why}"));
    mounted.mount(archive);
    for path in mounted.paths().take(8) {
        assert!(mounted.holds(path));
        if mounted.member(path, &mut reader).is_ok_and(|member| member.is_some_and(|member| member.len() <= MOST_READ)) {
            _ = mounted.read(path, &mut reader, &mut whole);
        }
    }
    packages(mounted, flags & 1 != 0);
    true
}
