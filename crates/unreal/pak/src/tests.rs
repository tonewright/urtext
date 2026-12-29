// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::{All, PakDepartures, Extractor, Guid, Keys, Pak, Refused};
use read_at::ReadAt;
use urtext_unreal_fixtures::{pak, pak_as, patterned, File, Layout, Packing, Recorded, CODECS, KEY, OTHER};

const REORDERED: PakDepartures = PakDepartures { version: Some(12), bits_reordered: true, partly_encrypted: true, size_first: true };

fn keys(keys: &[&[u8; 32]]) -> Keys {
    keys.iter().map(|key| **key).collect()
}

fn read_back(bytes: &dyn ReadAt, keys: &Keys, departures: PakDepartures, keep: &dyn crate::Keep) -> Vec<(String, Vec<u8>)> {
    let pak = Pak::open(bytes, keys, departures, keep).expect("opens");
    let mut extractor = Extractor::default();
    pak.paths()
        .map(|(n, path)| {
            let mut out = Vec::new();
            extractor.read(bytes, &pak.entry(n).expect("an entry"), &mut out).expect("reads");
            (path.to_string(), out)
        })
        .collect()
}

#[test]
fn a_pak_of_every_version_gives_back_its_files_by_the_codec_it_names_encrypted_or_not() {
    let files = |encrypted| [
        File { path: "Game/A/whole.uasset", data: patterned(6_000, 1), compressed: false, encrypted },
        File { path: "Game/A/blocks.uexp", data: patterned(9_000, 2), compressed: true, encrypted },
        File { path: "Game/B/one.uexp", data: patterned(300, 3), compressed: true, encrypted },
        File { path: "Game/A/again.uexp", data: patterned(4_096, 4), compressed: true, encrypted },
    ];
    for (version, names) in [(5, 0), (6, 0), (7, 0), (8, 4), (8, 5), (9, 5), (10, 5), (11, 5), (12, 5)] {
        for (packing, key) in CODECS.into_iter().flat_map(|(packing, _)| [(packing, None), (packing, Some(&KEY))]) {
            let files = files(key.map(|_| 0));
            let built = pak_as(&files, &["Game/A/gone.uasset"], &Layout { version, names, packing, key, ..Layout::default() });
            let keys = keys(&[&OTHER, &KEY]);
            let pak = Pak::open(&built.bytes, &keys, PakDepartures::STOCK, &|path: &str| !["Game/B/one.uexp", "Game/A/gone.uasset"].contains(&path)).expect("opens");
            let of = format!("{packing:?} in version {version} naming {names}, encrypted: {}", key.is_some());
            assert_eq!(pak.paths().map(|(_, path)| path).collect::<Vec<_>>(), ["Game/A/whole.uasset", "Game/A/blocks.uexp", "Game/A/again.uexp"], "{of}");
            assert_eq!(pak.deleted().collect::<Vec<_>>(), ["Game/A/gone.uasset"], "{of}");
            for (n, held) in [0, 1, 3].into_iter().enumerate() {
                let (entry, mut out) = (pak.entry(n).expect("an entry"), Vec::new());
                assert_eq!(entry.stored.data, built.data_at[held], "{of}");
                let read = Extractor::default().read(&built.bytes, &entry, &mut out);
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
        fn folder<'k>(&'k self, folder: &'k str) -> Option<crate::KeptNames<'k>> {
            self.0.lock().expect("one thread").push(folder.to_string());
            (folder != "Game/B/").then(|| Box::new(|name: &str| name != "b") as crate::KeptNames<'k>)
        }
    }
    let files = ["Game/A/a", "Game/A/b", "Game/B/a", "Game/B/C/a", "Game/A/c"].map(|path| File { path, data: vec![1], compressed: false, encrypted: None });
    let built = pak_as(&files, &[], &Layout { version: 7, ..Layout::default() });
    let asked = Asked(Default::default());
    let pak = Pak::open(&built.bytes, &Keys::default(), PakDepartures::STOCK, &asked).expect("opens");
    assert_eq!(pak.paths().map(|(_, path)| path).collect::<Vec<_>>(), ["Game/A/a", "Game/B/C/a", "Game/A/c"]);
    assert_eq!(asked.0.into_inner().expect("one thread"), ["Game/A/", "Game/B/", "Game/B/C/", "Game/A/"]);
}

#[test]
fn a_pak_of_reordered_entries_opens_with_whichever_key_fits_and_decrypts_only_what_each_entry_says() {
    let files = [
        File { path: "Game/whole.uasset", data: patterned(100, 1), compressed: false, encrypted: Some(0) },
        File { path: "Game/head.uexp", data: patterned(6_000, 2), compressed: true, encrypted: Some(2) },
        File { path: "Game/head.uasset", data: patterned(5_000, 3), compressed: false, encrypted: Some(2) },
        File { path: "Game/none.ubulk", data: patterned(3_000, 4), compressed: true, encrypted: Some(4) },
        File { path: "Game/all.ubulk", data: patterned(9_000, 5), compressed: true, encrypted: Some(0) },
    ];
    let built = pak(&files, true, Some(&KEY));
    let read = read_back(&built.bytes, &keys(&[&OTHER, &KEY]), REORDERED, &All);
    let wanted: Vec<(String, Vec<u8>)> = files.iter().map(|file| (file.path.to_string(), file.data.clone())).collect();
    assert_eq!(read, wanted);
}

#[test]
fn the_files_of_a_pak_are_ordered_by_their_places_without_their_blocks() {
    let files = ["Game/a.uexp", "Game/b.uexp", "Game/c.uexp"].map(|path| File { path, data: patterned(9_000, 1), compressed: true, encrypted: None });
    for version in [7, 11] {
        let built = pak_as(&files, &[], &Layout { version, ..Layout::default() });
        let pak = Pak::open(&built.bytes, &Keys::default(), PakDepartures::STOCK, &All).expect("opens");
        let places = [0, 1, 2].map(|n| pak.place(n).expect("a place"));
        assert!(places.is_sorted() && places.iter().zip(&built.data_at).all(|(place, data)| place < data), "{version}");
        assert_eq!(pak.place(3), Err(Refused::Malformed("a file number")));
    }
}

#[test]
fn an_encrypted_file_of_a_pak_whose_index_is_plain_is_refused_and_the_others_read() {
    let files = [("Game/a.uexp", Some(0), true), ("Game/b.uexp", Some(0), false), ("Game/c.uexp", None, true)];
    let files = files.map(|(path, encrypted, compressed)| File { path, data: patterned(9_000, 1), compressed, encrypted });
    let built = pak_as(&files, &[], &Layout { key: Some(&KEY), plain_index: true, ..Layout::default() });
    let pak = Pak::open(&built.bytes, &keys(&[&KEY]), PakDepartures::STOCK, &All).expect("opens");
    let read = [0, 1, 2].map(|n| Extractor::default().read(&built.bytes, &pak.entry(n).expect("an entry"), &mut Vec::new()));
    let refused = Err(Refused::unsupported("an encrypted file of a pak whose index is not"));
    assert_eq!(read, [refused.clone(), refused, Ok(())]);
}

#[test]
fn a_pak_none_of_the_keys_opens_is_refused_by_its_guid() {
    let built = pak(&[File { path: "Game/a.uasset", data: patterned(10, 1), compressed: false, encrypted: None }], true, Some(&KEY));
    assert_eq!(Pak::open(&built.bytes, &keys(&[&OTHER]), REORDERED, &All).err(), Some(Refused::NoKey(Some(Guid::default().spelled()))));
}

#[test]
fn a_file_that_is_no_pak_is_refused_for_what_it_lacks() {
    let open = |bytes: &Vec<u8>| Pak::open(bytes, &Keys::default(), PakDepartures::STOCK, &All).err();
    assert_eq!(open(&vec![0; 10]), Some(Refused::Short));
    assert_eq!(open(&vec![0; 300]), Some(Refused::Magic));
    let mut built = pak(&[], false, None).bytes;
    let version = built.len() - 221 + 21;
    built[version..version + 4].copy_from_slice(&9u32.to_le_bytes());
    assert_eq!(open(&built), Some(Refused::Version(9)));
    let mut frozen = pak_as(&[], &[], &Layout { version: 9, ..Layout::default() }).bytes;
    let at = frozen.len() - 161;
    frozen[at] = 1;
    assert_eq!(open(&frozen), Some(Refused::unsupported("a pak with a frozen index")));
}

#[test]
fn an_entry_claiming_more_than_a_block_holds_is_refused_before_it_is_made() {
    let built = pak(&[File { path: "Game/a.uexp", data: patterned(100, 1), compressed: true, encrypted: None }], false, None);
    let pak = Pak::open(&built.bytes, &Keys::default(), PakDepartures::STOCK, &All).expect("opens");
    let mut entry = pak.entry(0).expect("an entry");
    for (size, refused) in [(1 << 45, Refused::Malformed("a block's size")), (1 << 31, Refused::Corrupt)] {
        (entry.stored.size, entry.stored.block_size) = (size, size);
        assert_eq!(Extractor::default().read(&built.bytes, &entry, &mut Vec::new()), Err(refused));
    }
    (entry.stored.size, entry.stored.method, entry.stored.encrypted) = (u64::MAX - 5, 0, true);
    assert_eq!(Extractor::default().read(&built.bytes, &entry, &mut Vec::new()), Err(Refused::Malformed("a block")));
}

#[test]
fn a_range_of_an_entry_is_the_bytes_of_the_whole_read_there_however_it_is_stored() {
    let files = [
        File { path: "Game/blocks.uexp", data: patterned(10_000, 2), compressed: true, encrypted: None },
        File { path: "Game/head.uexp", data: patterned(10_000, 3), compressed: true, encrypted: Some(2) },
        File { path: "Game/stored.uasset", data: patterned(6_000, 4), compressed: false, encrypted: None },
        File { path: "Game/sealed.uasset", data: patterned(6_000, 5), compressed: false, encrypted: Some(0) },
        File { path: "Game/tail.uasset", data: patterned(6_000, 6), compressed: false, encrypted: Some(2) },
    ];
    let built = pak(&files, true, Some(&KEY));
    let source = Recorded::new(&built.bytes[..]);
    let pak = Pak::open(&source, &keys(&[&KEY]), REORDERED, &All).expect("opens");
    let mut extractor = Extractor::default();
    for (n, file) in files.iter().enumerate() {
        let entry = pak.entry(n).expect("an entry");
        for (from, len) in [(0, 0), (5, 10), (4090, 12), (4096, 4096), (3000, 3000), (0, file.data.len()), (file.data.len() - 1, 1)] {
            let len = len.min(file.data.len() - from);
            let mut out = Vec::new();
            source.take();
            extractor.read_range(&source, &entry, from as u64, len as u64, &mut out).expect("reads");
            assert_eq!(out, file.data[from..from + len], "{} at {from} for {len}", file.path);
            assert!(file.compressed || source.take().iter().all(|read| read.1 <= len + 32), "{} at {from} for {len}", file.path);
        }
        let mut out = Vec::new();
        assert_eq!(extractor.read_range(&built.bytes, &entry, file.data.len() as u64, 1, &mut out), Err(Refused::Short));
    }
}

