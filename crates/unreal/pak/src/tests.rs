// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::{rank, Departures, Extractor, Guid, Keys, Mounted, Pak, Refused};
use read_at::ReadAt;
use urtext_unreal_fixtures::{pak, pak_as, pak_deleting, File, Layout, Packing, KEY, OTHER};

const REORDERED: Departures = Departures { version: Some(12), bits_reordered: true, partly_encrypted: true, size_first: true };

fn data(n: usize, seed: usize) -> Vec<u8> {
    (0..n).map(|i| ((i * 31 + seed * 7) % 251) as u8).collect()
}

fn keys(keys: &[&[u8; 32]]) -> Keys {
    keys.iter().map(|key| **key).collect()
}

fn read_back(bytes: &dyn ReadAt, keys: &Keys, departures: Departures, keep: &dyn crate::Keep) -> Vec<(String, Vec<u8>)> {
    let pak = Pak::open(bytes, keys, departures, keep).expect("opens");
    let mut extractor = Extractor::default();
    pak.paths()
        .map(|(n, path)| {
            let mut out = Vec::new();
            extractor.read(&pak, bytes, &pak.entry(n).expect("an entry"), &mut out).expect("reads");
            (path.to_string(), out)
        })
        .collect()
}

#[test]
fn a_stock_pak_gives_back_each_kept_file_stored_whole_or_in_blocks() {
    let files = [
        File { path: "Game/a.uasset", data: data(100, 1), compressed: false, encrypted: None },
        File { path: "Game/b.uexp", data: data(4_097, 2), compressed: true, encrypted: None },
        File { path: "Game/c.ubulk", data: data(50, 3), compressed: true, encrypted: None },
    ];
    let built = pak(&files, false, None);
    let read = read_back(&built.bytes, &Keys::default(), Departures::default(), &|path: &str| !path.ends_with(".ubulk"));
    assert_eq!(read, vec![("Game/a.uasset".to_string(), files[0].data.clone()), ("Game/b.uexp".to_string(), files[1].data.clone())]);
    let pak = Pak::open(&built.bytes, &Keys::default(), Departures::default(), &|_: &str| true).expect("opens");
    assert_eq!(pak.entry(1).expect("an entry").data(), built.data_at[1]);
}

const PACKINGS: [Packing; 5] = [Packing::Oodle, Packing::Lz4, Packing::Zlib, Packing::Gzip, Packing::Zstd];

#[test]
fn a_pak_of_every_version_gives_back_its_files_by_the_codec_it_names_encrypted_or_not() {
    let files = |encrypted| [
        File { path: "Game/A/whole.uasset", data: data(6_000, 1), compressed: false, encrypted },
        File { path: "Game/A/blocks.uexp", data: data(9_000, 2), compressed: true, encrypted },
        File { path: "Game/B/one.uexp", data: data(300, 3), compressed: true, encrypted },
        File { path: "Game/A/again.uexp", data: data(4_096, 4), compressed: true, encrypted },
    ];
    for (version, names) in [(5, 0), (6, 0), (7, 0), (8, 4), (8, 5), (9, 5), (10, 5), (11, 5), (12, 5)] {
        for (packing, key) in PACKINGS.into_iter().flat_map(|packing| [(packing, None), (packing, Some(&KEY))]) {
            let files = files(key.map(|_| 0));
            let built = pak_as(&files, &["Game/A/gone.uasset"], &Layout { version, names, packing, key, ..Layout::default() });
            let keys = keys(&[&OTHER, &KEY]);
            let pak = Pak::open(&built.bytes, &keys, Departures::default(), &|path: &str| path != "Game/B/one.uexp").expect("opens");
            let of = format!("{packing:?} in version {version} naming {names}, encrypted: {}", key.is_some());
            assert_eq!(pak.paths().map(|(_, path)| path).collect::<Vec<_>>(), ["Game/A/whole.uasset", "Game/A/blocks.uexp", "Game/A/again.uexp"], "{of}");
            assert_eq!(pak.deleted().collect::<Vec<_>>(), ["Game/A/gone.uasset"], "{of}");
            for (n, held) in [0, 1, 3].into_iter().enumerate() {
                let (entry, mut out) = (pak.entry(n).expect("an entry"), Vec::new());
                assert_eq!(entry.data(), built.data_at[held], "{of}");
                let read = Extractor::default().read(&pak, &built.bytes, &entry, &mut out);
                match version < 8 && files[held].compressed && !matches!(packing, Packing::Zlib | Packing::Gzip) {
                    true => assert_eq!(read, Err(Refused::Compression("a game's own".to_string())), "{of}"),
                    false => assert!(read == Ok(()) && out == files[held].data, "{of}: {read:?}"),
                }
            }
        }
    }
}

#[test]
fn a_folder_is_asked_of_once_for_the_files_that_follow_each_other_in_it() {
    struct Asked(std::sync::Mutex<Vec<String>>);
    impl crate::Keep for Asked {
        fn folder<'k>(&'k self, folder: &'k str) -> Option<crate::Names<'k>> {
            self.0.lock().expect("one thread").push(folder.to_string());
            (folder != "Game/B/").then(|| Box::new(|name: &str| name != "b") as crate::Names<'k>)
        }
    }
    let files = ["Game/A/a", "Game/A/b", "Game/B/a", "Game/B/C/a", "Game/A/c"].map(|path| File { path, data: vec![1], compressed: false, encrypted: None });
    let built = pak_as(&files, &[], &Layout { version: 7, ..Layout::default() });
    let asked = Asked(Default::default());
    let pak = Pak::open(&built.bytes, &Keys::default(), Departures::default(), &asked).expect("opens");
    assert_eq!(pak.paths().map(|(_, path)| path).collect::<Vec<_>>(), ["Game/A/a", "Game/B/C/a", "Game/A/c"]);
    assert_eq!(asked.0.into_inner().expect("one thread"), ["Game/A/", "Game/B/", "Game/B/C/", "Game/A/"]);
}

#[test]
fn a_patch_paks_delete_records_are_held_apart_from_its_files_whatever_it_keeps() {
    let built = pak_deleting(&[File { path: "Game/kept.uasset", data: data(10, 1), compressed: false, encrypted: None }], &["Other/gone.uasset"], true, None);
    let pak = Pak::open(&built.bytes, &Keys::default(), REORDERED, &|path: &str| path.starts_with("Game/")).expect("opens");
    assert_eq!(pak.paths().map(|(_, path)| path).collect::<Vec<_>>(), ["Game/kept.uasset"]);
    assert_eq!(pak.deleted().collect::<Vec<_>>(), ["Other/gone.uasset"]);
}

#[test]
fn a_pak_of_reordered_entries_opens_with_whichever_key_fits_and_decrypts_only_what_each_entry_says() {
    let files = [
        File { path: "Game/whole.uasset", data: data(100, 1), compressed: false, encrypted: Some(0) },
        File { path: "Game/head.uexp", data: data(6_000, 2), compressed: true, encrypted: Some(2) },
        File { path: "Game/head.uasset", data: data(5_000, 3), compressed: false, encrypted: Some(2) },
        File { path: "Game/none.ubulk", data: data(3_000, 4), compressed: true, encrypted: Some(4) },
        File { path: "Game/all.ubulk", data: data(9_000, 5), compressed: true, encrypted: Some(0) },
    ];
    let built = pak(&files, true, Some(&KEY));
    let read = read_back(&built.bytes, &keys(&[&OTHER, &KEY]), REORDERED, &|_: &str| true);
    let wanted: Vec<(String, Vec<u8>)> = files.iter().map(|file| (file.path.to_string(), file.data.clone())).collect();
    assert_eq!(read, wanted);
}

#[test]
fn a_pak_none_of_the_keys_opens_is_refused_by_its_guid() {
    let built = pak(&[File { path: "Game/a.uasset", data: data(10, 1), compressed: false, encrypted: None }], true, Some(&KEY));
    assert_eq!(Pak::open(&built.bytes, &keys(&[&OTHER]), REORDERED, &|_: &str| true).err(), Some(Refused::NoKey(Guid::default())));
}

#[test]
fn a_file_that_is_no_pak_is_refused_for_what_it_lacks() {
    let open = |bytes: &Vec<u8>| Pak::open(bytes, &Keys::default(), Departures::default(), &|_: &str| true).err();
    assert_eq!(open(&vec![0; 10]), Some(Refused::Short));
    assert_eq!(open(&vec![0; 300]), Some(Refused::Magic));
    let mut built = pak(&[], false, None).bytes;
    let version = built.len() - 221 + 21;
    built[version..version + 4].copy_from_slice(&9u32.to_le_bytes());
    assert_eq!(open(&built), Some(Refused::Version(9)));
    let mut frozen = pak_as(&[], &[], &Layout { version: 9, ..Layout::default() }).bytes;
    let at = frozen.len() - 161;
    frozen[at] = 1;
    assert_eq!(open(&frozen), Some(Refused::Layout("a frozen index")));
}

#[test]
fn an_entry_claiming_more_than_a_block_holds_is_refused_before_it_is_made() {
    let built = pak(&[File { path: "Game/a.uexp", data: data(100, 1), compressed: true, encrypted: None }], false, None);
    let pak = Pak::open(&built.bytes, &Keys::default(), Departures::default(), &|_: &str| true).expect("opens");
    let mut entry = pak.entry(0).expect("an entry");
    for (size, refused) in [(1 << 45, Refused::Layout("a block's size")), (1 << 31, Refused::Corrupt)] {
        (entry.size, entry.block_size) = (size, size);
        assert_eq!(Extractor::default().read(&pak, &built.bytes, &entry, &mut Vec::new()), Err(refused));
    }
    (entry.size, entry.method, entry.encrypted) = (u64::MAX - 5, 0, true);
    assert_eq!(Extractor::default().read(&pak, &built.bytes, &entry, &mut Vec::new()), Err(Refused::Layout("a block")));
}

#[test]
fn a_range_of_an_entry_is_the_bytes_of_the_whole_read_there_however_it_is_stored() {
    let files = [
        File { path: "Game/blocks.uexp", data: data(10_000, 2), compressed: true, encrypted: None },
        File { path: "Game/head.uexp", data: data(10_000, 3), compressed: true, encrypted: Some(2) },
        File { path: "Game/stored.uasset", data: data(6_000, 4), compressed: false, encrypted: None },
        File { path: "Game/sealed.uasset", data: data(6_000, 5), compressed: false, encrypted: Some(0) },
        File { path: "Game/tail.uasset", data: data(6_000, 6), compressed: false, encrypted: Some(2) },
    ];
    let built = pak(&files, true, Some(&KEY));
    let pak = Pak::open(&built.bytes, &keys(&[&KEY]), REORDERED, &|_: &str| true).expect("opens");
    let mut extractor = Extractor::default();
    for (n, file) in files.iter().enumerate() {
        let entry = pak.entry(n).expect("an entry");
        for (from, len) in [(0, 0), (5, 10), (4090, 12), (4096, 4096), (3000, 3000), (0, file.data.len()), (file.data.len() - 1, 1)] {
            let len = len.min(file.data.len() - from);
            let mut out = Vec::new();
            extractor.read_range(&pak, &built.bytes, &entry, from as u64, len as u64, &mut out).expect("reads");
            assert_eq!(out, file.data[from..from + len], "{} at {from} for {len}", file.path);
        }
        let mut out = Vec::new();
        assert_eq!(extractor.read_range(&pak, &built.bytes, &entry, file.data.len() as u64, 1, &mut out), Err(Refused::Short));
    }
}

struct Largest<'a>(&'a Vec<u8>, std::sync::atomic::AtomicUsize);

impl ReadAt for Largest<'_> {
    fn read_at(&self, offset: u64, out: &mut [u8]) -> std::io::Result<()> {
        self.1.fetch_max(out.len(), std::sync::atomic::Ordering::Relaxed);
        self.0.read_at(offset, out)
    }

    fn len(&self) -> u64 {
        ReadAt::len(self.0)
    }
}

#[test]
fn a_range_of_an_uncompressed_entry_reads_only_the_bytes_it_names_and_the_encrypted_blocks_around_them() {
    let data: Vec<u8> = (0..6_000).map(|i| (i * 7) as u8).collect();
    let files = [File { path: "Game/tail.uasset", data: data.clone(), compressed: false, encrypted: Some(2) }, File { path: "Game/sealed.uasset", data: data.clone(), compressed: false, encrypted: Some(0) }];
    let built = pak(&files, true, Some(&KEY));
    let source = Largest(&built.bytes, 0.into());
    let pak = Pak::open(&source, &keys(&[&KEY]), REORDERED, &|_: &str| true).expect("opens");
    let mut extractor = Extractor::default();
    for n in 0..files.len() {
        let mut out = Vec::new();
        source.1.store(0, std::sync::atomic::Ordering::Relaxed);
        extractor.read_range(&pak, &source, &pak.entry(n).expect("an entry"), 5, 10, &mut out).expect("reads");
        assert_eq!(out, data[5..15]);
        assert!(source.1.load(std::sync::atomic::Ordering::Relaxed) <= 32);
    }
}

#[test]
fn a_key_is_never_shown() {
    assert_eq!(format!("{:?} {:?}", crate::Key::new(KEY), keys(&[&KEY])), "Key(..) Keys([Key(..)])");
}

fn holding(path: &'static str, byte: u8) -> File {
    File { path, data: vec![byte; 20], compressed: true, encrypted: None }
}

#[test]
fn a_patch_mounts_over_every_other_pak_and_a_higher_one_over_a_lower_whatever_the_case() {
    let mut names = ["pak10_P.pak", "pakchunk0_10_P.pak", "Pakchunk1.pak", "pakchunk0_2_p.PAK", "pakchunk0.pak"];
    names.sort_by_key(|name| rank(name));
    assert_eq!(names, ["pakchunk0.pak", "Pakchunk1.pak", "pak10_P.pak", "pakchunk0_2_p.PAK", "pakchunk0_10_P.pak"]);
}

#[test]
fn a_path_is_the_last_paks_that_holds_it_gone_where_a_later_one_deletes_it_whatever_the_case_and_stems_come_in_file_order() {
    let base = pak(&[holding("Game/b.uexp", 1), holding("Game/b.uasset", 1), holding("Game/a.uexp", 2), holding("Game/a.uasset", 2), holding("Game/Gone.uasset", 3)], false, None);
    let patch = pak_deleting(&[holding("Game/B.uasset", 9)], &["Game/gone.uasset"], false, None);
    let mut mounted = Mounted::default();
    for bytes in [base.bytes, patch.bytes] {
        let pak = Pak::open(&bytes, &Keys::default(), Departures::default(), &|_: &str| true).expect("opens");
        mounted.mount(bytes, pak);
    }
    let (mut extractor, mut out) = (Extractor::default(), Vec::new());
    assert_eq!((mounted.stems(), mounted.holds("Game/Gone.uasset")), (vec!["Game/B", "Game/a"], false));
    assert_eq!((mounted.read("Game/b.uasset", &mut extractor, &mut out), &out[..]), (Ok(true), &[9; 20][..]));
    assert_eq!((mounted.read("Game/b.uexp", &mut extractor, &mut out), &out[..]), (Ok(true), &[1; 20][..]));
    assert_eq!((mounted.read("Game/Gone.uasset", &mut extractor, &mut out), out.len()), (Ok(false), 0));
}
