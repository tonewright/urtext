// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use urtext_iostore::{ChunkId, Container, Extractor, Keys};
use urtext_mounted::{archives, Mounted, PakDepartures, Reader};
use urtext_unreal_fixtures::KEY;

use crate::game::packages;
use crate::parted;

const MOST_READ: u64 = 1 << 20;

/// The reader of IoStore containers: [`crate::joined`]'s flags, which are not used, then its table and the one file of
/// its chunks, its key that of the fixtures. A range of a chunk is what the whole holds there, and a chunk found by its
/// id has that id.
pub fn container(input: &[u8]) -> bool {
    let Some((_, toc, part)) = parted(input) else { return false };
    let Ok(container) = Container::open(&toc, &Keys::from_iter([KEY]), &|_: &str| true) else { return false };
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
    let (mut mounted, mut reader) = (Mounted::default(), Reader::default());
    let archive = archives(files).remove(0);
    assert_eq!(archive.open(&Keys::from_iter([KEY]), PakDepartures::STOCK, &|_: &str| true).is_ok(), container.parts() == 1);
    mounted.mount(archive);
    for path in mounted.paths().take(8) {
        assert!(mounted.holds(path));
        _ = mounted.member(path, &mut reader).map(|member| member.is_some());
    }
    packages(mounted, false);
    true
}
