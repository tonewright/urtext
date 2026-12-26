// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use urtext_iostore::{ChunkId, Container, Extractor, Keys};
use urtext_mounted::{archives, All, Mounted, PakDepartures};
use urtext_unreal_fixtures::KEY;

use crate::game::{packages, MOST_READ};
use crate::parted;

/// Runs the reader of IoStore containers. The input is [`crate::joined`]: unused flags, the table (`.utoc`) and one
/// `.ucas`. Part of a chunk must be the same part of the whole, and a chunk found by its id must have that id.
pub fn container(input: &[u8]) -> bool {
    let Some((_, toc, part)) = parted(input) else { return false };
    let Ok(container) = Container::open(&toc, &Keys::from_iter([KEY]), &All) else { return false };
    _ = (container.guid(), container.number(), container.paths().count());
    let parts = vec![part.to_vec(); container.parts().min(3)];
    let (mut extractor, mut whole, mut ranged) = (Extractor::default(), Vec::new(), Vec::new());
    for chunk in container.chunks().take(64) {
        let id: ChunkId = chunk.id();
        assert!(container.find(&id).is_none_or(|found| found.id() == id));
        let part = extractor.read_range(&parts, chunk, 3, 9, &mut ranged);
        if chunk.size() <= MOST_READ && extractor.read(&parts, chunk, &mut whole).is_ok() {
            assert_eq!(whole.len() as u64, chunk.size());
            assert!(part.is_err() == (whole.len() < 12) && (part.is_err() || ranged == whole[3..12]));
        }
    }
    let files = [("a.utoc".to_string(), toc.to_vec()), ("a.ucas".to_string(), part.to_vec())];
    let mut mounted = Mounted::default();
    let archive = archives(files).remove(0);
    assert_eq!(archive.open(&Keys::from_iter([KEY]), PakDepartures::STOCK, &All).is_ok(), container.parts() == 1);
    mounted.mount(archive);
    packages(mounted, false);
    true
}
