// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::io;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

use read_at::ReadAt;
use urtext_unreal_fixtures::{container, listing, Cooked, Packing, Shelving, KEY, OTHER};

use crate::{Chunk, ChunkId, Container, Extractor, Guid, Header, Keys, ChunkKind, PackageId, Refused};

const PACKINGS: [Packing; 5] = [Packing::Oodle, Packing::Lz4, Packing::Zlib, Packing::Gzip, Packing::Zstd];

fn data(n: usize, seed: usize) -> Vec<u8> {
    (0..n).map(|i| ((i * 31 + seed * 7) % 251) as u8).collect()
}

fn cooked(number: u8, kind: u8, path: Option<&'static str>, len: usize, compressed: bool) -> Cooked {
    Cooked { id: [number, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, kind], path, data: data(len, number.into()), compressed }
}

fn chunks(kinds: [u8; 3]) -> Vec<Cooked> {
    let [package, bulk, header] = kinds;
    vec![
        cooked(1, package, Some("Game/Hats/Top.uasset"), 9_000, true),
        cooked(1, bulk, Some("Game/Hats/Top.ubulk"), 20_000, false),
        cooked(2, package, Some("Game/Root.uasset"), 0, true),
        cooked(3, package, Some("Game/Hats/Tall/Silk.uasset"), 4_096, true),
        cooked(9, header, None, 70, false),
        cooked(4, package, Some("loose.uasset"), 5, false),
    ]
}

fn opened(toc: &[u8]) -> Container {
    Container::open(&toc, &[OTHER, KEY].into_iter().collect(), &|_: &str| true).expect("opens")
}

fn told<'a>(container: &'a Container, chunks: &'a [Cooked]) -> impl Iterator<Item = (Chunk<'a>, &'a Cooked)> + 'a {
    container.chunks().map(|chunk| {
        let id = chunk.id();
        let kind = id.kind.number(container.table.renumbered()).expect("a number");
        (chunk, chunks.iter().find(|cooked| cooked.id[..11] == id.name && cooked.id[11] == kind).expect("a chunk cooked"))
    })
}

#[test]
fn a_container_of_every_version_gives_back_its_chunks_by_path_and_by_id_whatever_packs_them() {
    for version in 1..=9 {
        let kinds = if version < 5 { [2, 3, 10] } else { [1, 2, 6] };
        for (packing, key, signed) in PACKINGS.into_iter().flat_map(|packing| [(packing, None, false), (packing, Some(&KEY), true)]) {
            if version == 1 && key.is_some() {
                continue;
            }
            let (chunks, of) = (chunks(kinds), format!("{packing:?} in version {version}, encrypted: {}", key.is_some()));
            let part = if version < 3 { 1 << 30 } else { 20_480 };
            let (toc, parts) = container(&chunks, &Shelving { version, packing, key, signed, part, apart: 2, ..Shelving::default() });
            let (container, mut extractor, mut out) = (opened(&toc), Extractor::default(), Vec::new());
            assert_eq!((container.parts(), container.number()), (parts.len(), 77), "{of}");
            assert!(version < 3 || parts.len() > 1, "{of}");
            let mut paths: Vec<&str> = container.paths().map(|(_, path)| path).collect();
            paths.sort_unstable();
            let listed = ["Game/Hats/Tall/Silk.uasset", "Game/Hats/Top.uasset", "Game/Hats/Top.ubulk", "Game/Root.uasset", "loose.uasset"];
            assert_eq!(paths, if version < 2 { &[][..] } else { &listed }, "{of}");
            for (n, path) in container.paths() {
                let chunk = container.file(n).expect("a chunk");
                extractor.read(&parts, chunk, &mut out).expect("reads");
                assert!(chunks.iter().any(|cooked| cooked.path == Some(path) && cooked.data == out), "{path}, {of}");
            }
            assert_eq!(container.chunks().count(), chunks.len());
            for (chunk, cooked) in told(&container, &chunks) {
                let id = chunk.id();
                let kind = [ChunkKind::Package, ChunkKind::Bulk, ChunkKind::Header][kinds.iter().position(|&kind| kind == cooked.id[11]).expect("a kind")];
                assert_eq!((id, id.number(), container.find(&id).map(|found| found.n)), (ChunkId::new(cooked.id[0].into(), 1, kind), cooked.id[0].into(), Some(chunk.n)), "{of}");
                extractor.read(&parts, chunk, &mut out).expect("reads");
                assert!(out == cooked.data, "{of}");
            }
            assert_eq!([ChunkKind::Package, ChunkKind::InitialLoad, ChunkKind::Other(200)].map(|kind| container.find(&ChunkId::new(8, 1, kind)).is_none()), [true; 3], "{of}");
        }
    }
}

#[test]
fn a_walk_asks_of_each_folder_with_files_once_and_then_of_its_names() {
    struct Hats(std::sync::Mutex<Vec<String>>);
    impl crate::Keep for Hats {
        fn folder<'k>(&'k self, folder: &'k str) -> Option<crate::KeptNames<'k>> {
            self.0.lock().expect("one thread").push(folder.to_string());
            folder.starts_with("Game/Hats/").then(|| Box::new(|name: &str| name.ends_with(".uasset")) as crate::KeptNames<'k>)
        }
    }
    let (toc, _) = container(&chunks([1, 2, 6]), &Shelving::default());
    let asked = Hats(Default::default());
    let container = Container::open(&toc, &Keys::default(), &asked).expect("opens");
    assert_eq!(container.paths().map(|(_, path)| path).collect::<Vec<_>>(), ["Game/Hats/Top.uasset", "Game/Hats/Tall/Silk.uasset"]);
    assert_eq!(asked.0.into_inner().expect("one thread"), ["", "Game/", "Game/Hats/", "Game/Hats/Tall/"]);
}

struct Counted<'a>(&'a Vec<u8>, &'a AtomicUsize);

impl ReadAt for Counted<'_> {
    fn read_at(&self, offset: u64, out: &mut [u8]) -> io::Result<()> {
        self.1.fetch_add(out.len(), Relaxed);
        self.0.read_at(offset, out)
    }

    fn len(&self) -> u64 {
        self.0.len() as u64
    }
}

#[test]
fn a_range_of_a_chunk_is_the_bytes_of_the_whole_read_there_from_the_blocks_that_hold_it_alone() {
    let held = chunks([1, 2, 6]);
    for (key, packing) in [(None, Packing::Zlib), (Some(&KEY), Packing::Oodle)] {
        let (toc, parts) = container(&held, &Shelving { key, packing, ..Shelving::default() });
        let (container, mut extractor, mut out, read) = (opened(&toc), Extractor::default(), Vec::new(), AtomicUsize::new(0));
        let parts: Vec<Counted> = parts.iter().map(|part| Counted(part, &read)).collect();
        for (chunk, cooked) in told(&container, &held) {
            let size = cooked.data.len();
            for (from, len) in [(0, 0), (5, 10), (4_090, 12), (4_096, 4_096), (3_000, 9_000), (0, size), (size.saturating_sub(1), 1)] {
                let from = from.min(size);
                let len = len.min(size - from);
                read.store(0, Relaxed);
                extractor.read_range(&parts, chunk, from as u64, len as u64, &mut out).expect("reads");
                assert!(out == cooked.data[from..from + len], "{from} for {len}");
                assert!(read.load(Relaxed) <= if len == 0 { 0 } else { len + 2 * 0x1010 }, "{from} for {len}");
            }
            assert_eq!(extractor.read_range(&parts, chunk, size as u64, 1, &mut out), Err(Refused::Short));
        }
    }
}

#[test]
fn a_table_that_is_none_or_that_no_key_opens_is_refused_for_what_it_lacks() {
    let open = |toc: &Vec<u8>, keys: &[[u8; 32]]| Container::open(toc, &keys.iter().copied().collect(), &|_: &str| true).err();
    assert_eq!([open(&vec![0; 10], &[]), open(&vec![0; 300], &[])], [Some(Refused::Short), Some(Refused::Magic)]);
    let (sealed, _) = container(&chunks([1, 2, 6]), &Shelving { key: Some(&KEY), ..Shelving::default() });
    assert_eq!(open(&sealed, &[OTHER]), Some(Refused::NoKey(Guid::default())));
    let (untold, _) = container(&chunks([2, 3, 10]), &Shelving { version: 1, key: Some(&KEY), ..Shelving::default() });
    assert_eq!(open(&untold, &[KEY]), Some(Refused::NoKey(Guid::default())));
    let (mut later, _) = container(&[], &Shelving::default());
    later[16] = 10;
    assert_eq!(open(&later, &[]), Some(Refused::Version(10)));
    later[16] = 5;
    later[36..40].copy_from_slice(&256u32.to_le_bytes());
    assert_eq!(open(&later, &[]), Some(Refused::Layout("a table's header")), "more codecs than a block can name");
    later[36..40].copy_from_slice(&1u32.to_le_bytes());
    later[24..28].copy_from_slice(&u32::MAX.to_le_bytes());
    assert_eq!(open(&later, &[]), Some(Refused::Short));
}

#[test]
fn a_chunk_whose_blocks_do_not_hold_it_is_refused_before_room_is_made_for_it() {
    let held = [cooked(1, 1, Some("Game/a.uasset"), 9_000, true)];
    let (toc, parts) = container(&held, &Shelving { packing: Packing::Lz4, ..Shelving::default() });
    let read = |at: usize, bytes: &[u8]| {
        let mut toc = toc.clone();
        toc[at..at + bytes.len()].copy_from_slice(bytes);
        let container = opened(&toc);
        Extractor::default().read(&parts, container.file(0).expect("a chunk"), &mut Vec::new())
    };
    let (extent, blocks) = (144 + 12, 144 + 12 + 10 + 4);
    assert_eq!(read(extent, &[0]), Ok(()));
    assert_eq!(read(extent + 5, &[0xff]), Err(Refused::Layout("a chunk's place")));
    assert_eq!(read(extent + 8, &[0x2f]), Err(Refused::Corrupt), "more than the last block holds");
    assert_eq!(read(blocks + 12, &[0; 5]), Err(Refused::Layout("a block's place")), "two blocks of the same bytes");
    assert_eq!(read(blocks + 8, &[0, 0, 0xff]), Err(Refused::Corrupt), "more than LZ4 could pack");
    assert_eq!(read(blocks + 24, &[0, 0, 0, 1]), Err(Refused::Short), "past its file");
    let (whole, mut out) = (opened(&toc), Vec::new());
    assert_eq!(Extractor::default().read(&[Vec::new()], whole.file(0).expect("a chunk"), &mut out), Err(Refused::Short), "a file cut short");
    assert_eq!(Extractor::default().read::<Vec<u8>>(&[], whole.file(0).expect("a chunk"), &mut out), Err(Refused::Layout("a container's part")));
    assert_eq!(out.capacity(), 0);
    let (mut hollow, _) = container(&[cooked(1, 1, Some("Game/a.uasset"), 0, false)], &Shelving::default());
    hollow[44..48].fill(0);
    hollow[extent + 9] = 1;
    let hollow = opened(&hollow);
    assert_eq!(Extractor::default().read(&parts, hollow.file(0).expect("a chunk"), &mut Vec::new()), Err(Refused::Layout("a chunk's place")), "in no block, of no size");
    assert_eq!(read(blocks + 11, &[9]), Err(Refused::Compression("unnamed".to_string())));
}

#[test]
fn a_table_cut_anywhere_is_malformed_and_never_a_disk_that_failed() {
    for key in [None, Some(&KEY)] {
        let (toc, _) = container(&[cooked(1, 1, Some("Game/a.uasset"), 90, true)], &Shelving { key, signed: true, ..Shelving::default() });
        for len in 0..toc.len() - 33 {
            let refused = Container::open(&&toc[..len], &[KEY].into_iter().collect(), &|_: &str| true).err();
            assert!(matches!(refused, Some(Refused::Short | Refused::Layout(_))), "{len}: {refused:?}");
        }
    }
}

#[test]
fn a_container_that_lists_no_file_opens_whatever_its_mount_point() {
    let (mut toc, parts) = container(&[cooked(1, 1, None, 5, false)], &Shelving::default());
    let at = toc.windows(9).position(|bytes| bytes == b"../../../").expect("a mount point");
    toc[at] = b'?';
    let container = opened(&toc);
    let mut out = Vec::new();
    Extractor::default().read(&parts, container.chunks().next().expect("a chunk"), &mut out).expect("reads");
    assert_eq!((container.len(), out), (0, data(5, 1)));
}

#[test]
fn a_directory_that_leads_back_to_itself_is_refused() {
    let (toc, _) = container(&[cooked(1, 1, Some("Game/a.uasset"), 1, false)], &Shelving::default());
    let folders = toc.windows(9).position(|bytes| bytes == b"../../../").expect("a mount point") + 10 + 4;
    for (word, refused) in [(5, "a folder's number"), (6, "a folder's number"), (10, "a file's number")] {
        let mut toc = toc.clone();
        let at = folders + word * 4;
        toc[at..at + 4].copy_from_slice(&0u32.to_le_bytes());
        assert_eq!(Container::open(&toc, &Keys::default(), &|_: &str| true).err(), Some(Refused::Layout(refused)), "{word}");
    }
}

#[test]
fn a_header_lists_what_each_package_imports_from_and_refuses_an_entry_past_its_end() {
    let packages: [(u64, &[u64]); 3] = [(9, &[4, 5]), (4, &[]), (7, &[9])];
    for version in 1..=6 {
        let chunk = listing(version, &packages);
        let header = Header::read(&chunk).expect("reads");
        assert_eq!(header.packages().collect::<Vec<_>>(), [4, 7, 9].map(PackageId));
        assert_eq!([9, 4, 7, 5].map(|id| header.imported(PackageId(id)).expect("listed")), [Some(vec![PackageId(4), PackageId(5)]), Some(vec![]), Some(vec![PackageId(9)]), None], "{version}");
        for len in 0..chunk.len() - 20 {
            assert!(Header::read(&chunk[..len]).is_err(), "{version} at {len}");
        }
        let mut spoilt = chunk;
        let entry = spoilt.len() - 20 - 24 - if version < 3 { 24 } else { 16 } + if version < 3 { 8 } else { 0 };
        spoilt[entry + 5] = 1;
        assert_eq!(Header::read(&spoilt).expect("reads").imported(PackageId(7)), Err(Refused::Short), "{version}");
    }
    assert_eq!(Header::read(&listing(7, &packages)).err(), Some(Refused::Version(7)));
    assert_eq!(Header::read(&[0; 40]).err(), Some(Refused::Magic));
}
