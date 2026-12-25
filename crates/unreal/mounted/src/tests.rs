// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::{archives, ChunkId, PakDepartures, Keys, ChunkKind, Mounted, PackageId, Reader, Refused};
use urtext_cursor::Ranges;
use urtext_unreal_fixtures::{container, listing, pak, pak_deleting, Cooked, File, Shelving};

type Files = Vec<(String, Vec<u8>)>;

fn mounted(folders: Vec<Files>) -> Mounted<Vec<u8>> {
    let mut mounted = Mounted::default();
    for archive in folders.into_iter().flat_map(archives) {
        archive.open(&Keys::default(), PakDepartures::STOCK, &|_: &str| true).expect("opens");
        mounted.mount(archive);
    }
    mounted
}

fn shelved(stem: &str, chunks: &[Cooked], shelving: &Shelving) -> Files {
    let (toc, parts) = container(chunks, shelving);
    let named = |n| if n == 0 { format!("{stem}.UCAS") } else { format!("{stem}_s{n}.ucas") };
    let parts = parts.into_iter().enumerate().map(|(n, part)| (named(n), part));
    parts.chain([(format!("{stem}.utoc"), toc)]).collect()
}

fn holding(path: &'static str, byte: u8) -> File {
    File { path, data: vec![byte; 20], compressed: true, encrypted: None }
}

#[test]
fn a_patch_mounts_over_every_other_container_and_a_higher_one_over_a_lower_whatever_the_case() {
    let names = ["pak10_P.pak", "pakchunk0_10_P.pak", "Pakchunk1.pak", "pakchunk0_2_p.PAK", "pakchunk0.utoc", "pakchunk0.ucas", "pakchunk0.sig", "pak", "pakchunk0.pak"];
    let ranked = archives(names.map(|name| (name.to_string(), ())));
    assert_eq!(ranked.iter().map(|archive| archive.name()).collect::<Vec<_>>(), ["pakchunk0.pak", "pakchunk0.utoc", "Pakchunk1.pak", "pak10_P.pak", "pakchunk0_2_p.PAK", "pakchunk0_10_P.pak"]);
}

#[test]
fn a_path_is_the_last_paks_that_holds_it_gone_where_a_later_one_deletes_it_whatever_the_case_and_packages_come_in_file_order() {
    let base = pak(&[holding("Game/b.uexp", 1), holding("Game/b.uasset", 1), holding("Game/l.umap", 4), holding("Game/a.uexp", 2), holding("Game/a.uasset", 2), holding("Game/Gone.uasset", 3)], false, None);
    let patch = pak_deleting(&[holding("Game/B.uasset", 9)], &["Game/gone.uasset"], false, None);
    let mounted = mounted(vec![vec![("one_P.pak".into(), patch.bytes), ("two.pak".into(), base.bytes)]]);
    let (mut reader, mut out) = (Reader::default(), Vec::new());
    assert_eq!((mounted.packages(), mounted.holds("Game/Gone.uasset")), (vec!["Game/B.uasset", "Game/l.umap", "Game/a.uasset"], false));
    assert_eq!(mounted.in_disk_order(), ["Game/b.uexp", "Game/l.umap", "Game/a.uexp", "Game/a.uasset", "Game/B.uasset"]);
    assert_eq!((mounted.read("Game/b.uasset", &mut reader, &mut out), &out[..]), (Ok(true), &[9; 20][..]));
    assert_eq!((mounted.read("Game/b.uexp", &mut reader, &mut out), &out[..]), (Ok(true), &[1; 20][..]));
    assert_eq!((mounted.read("Game/Gone.uasset", &mut reader, &mut out), out.len()), (Ok(false), 0));
}

#[test]
fn a_container_mounts_beside_paks_its_files_read_and_deleted_as_theirs() {
    let cooked = |path, byte: u8| Cooked { id: [byte, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1], path: Some(path), data: vec![byte; 20], compressed: true };
    let base = pak(&[holding("Game/a.uasset", 1), holding("Game/c.ini", 2)], false, None);
    let shelf = shelved("a", &[cooked("Game/b.uasset", 3), cooked("Game/A.uasset", 4), cooked("Game/gone.uasset", 5)], &Shelving::default());
    let patch = pak_deleting(&[], &["Game/gone.uasset"], false, None);
    let folder = shelf.into_iter().chain([("a.pak".into(), base.bytes), ("b.pak".into(), patch.bytes)]).collect();
    let mounted = mounted(vec![folder]);
    let (mut reader, mut out) = (Reader::default(), Vec::new());
    assert_eq!(mounted.packages(), ["Game/b.uasset", "Game/A.uasset"]);
    assert_eq!(mounted.in_disk_order(), ["Game/c.ini", "Game/b.uasset", "Game/A.uasset"]);
    for (path, byte) in [("Game/a.uasset", 4), ("Game/b.uasset", 3), ("Game/c.ini", 2)] {
        assert_eq!((mounted.read(path, &mut reader, &mut out), &out[..]), (Ok(true), &[byte; 20][..]), "{path}");
        assert_eq!(mounted.chunk_of(path).map(|id| id.name[0]), Some(byte).filter(|_| path != "Game/c.ini"), "{path}");
        let mut member = mounted.member(path, &mut reader).expect("held").expect("read");
        assert_eq!((member.len(), member.range(3, 5, &mut out), &out[..]), (20, Ok(()), &[byte; 5][..]), "{path}");
    }
    assert!(!mounted.holds("Game/gone.uasset"));
}

#[test]
fn a_container_is_opened_with_every_file_of_its_chunks_and_refused_where_one_is_not_there() {
    let cooked = |path, byte: u8| Cooked { id: [byte, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1], path: Some(path), data: vec![byte; 70_000], compressed: false };
    let files = shelved("pakchunk0", &[cooked("Game/a.uasset", 1), cooked("Game/b.uasset", 2)], &Shelving { part: 1 << 17, ..Shelving::default() });
    assert_eq!(files.len(), 3);
    let (mut reader, mut out) = (Reader::default(), Vec::new());
    assert_eq!((mounted(vec![files.clone()]).read("Game/b.uasset", &mut reader, &mut out), out), (Ok(true), vec![2; 70_000]));
    let short = archives(files.into_iter().filter(|(name, _)| !name.contains("_s1"))).remove(0);
    assert_eq!(short.open(&Keys::default(), PakDepartures::STOCK, &|_: &str| true), Err(Refused::Io(std::io::ErrorKind::NotFound)));
    let mut mounted = Mounted::default();
    mounted.mount(short);
    assert_eq!(mounted.paths().count(), 0);
}

#[test]
fn a_container_named_as_anothers_second_part_keeps_its_own_file() {
    let cooked = |path, byte: u8| [Cooked { id: [byte, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1], path: Some(path), data: vec![byte; 20], compressed: false }];
    let files = [shelved("a", &cooked("Game/a.uasset", 1), &Shelving::default()), shelved("a_s1", &cooked("Game/b.uasset", 2), &Shelving::default())].concat();
    let (mounted, mut out) = (mounted(vec![files]), Vec::new());
    assert_eq!((mounted.read("Game/b.uasset", &mut Reader::default(), &mut out), out), (Ok(true), vec![2; 20]));
}

#[test]
fn a_chunk_is_the_last_containers_that_holds_it_and_what_a_package_imports_from_is_that_containers_word() {
    let holding = |byte: u8, imported: &[u64], listed: bool| {
        let chunk = |number: u8, kind: u8, data| Cooked { id: [number, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, kind], path: None, data, compressed: true };
        let header = if listed { listing(2, &[(4, imported)]) } else { vec![0; 40] };
        shelved("a", &[chunk(4, 2, vec![byte; 20]), chunk(77, 10, header)], &Shelving { version: 3, ..Shelving::default() })
    };
    let mut folders = Vec::new();
    let (package, mut mounted) = (ChunkId::new(4, 0, ChunkKind::Package), mounted(Vec::new()));
    let (mut reader, mut out) = (Reader::default(), Vec::new());
    assert_eq!((mounted.chunk(&package, &mut reader, &mut out), mounted.imported(PackageId(4), &mut reader)), (Ok(false), Ok(None)));
    for (byte, imported, listed) in [(1, &[8, 9][..], true), (2, &[7], true), (3, &[], false)] {
        folders.push(holding(byte, imported, listed));
        mounted = super::tests::mounted(folders.clone());
        assert_eq!((mounted.chunk(&package, &mut reader, &mut out), &out[..]), (Ok(true), &[byte; 20][..]));
        for _ in 0..2 {
            assert_eq!(mounted.imported(PackageId(4), &mut reader), Ok(listed.then(|| imported.iter().copied().map(PackageId).collect())));
        }
    }
    mounted.chunk_member(&package, &mut reader).expect("held").range(3, 2, &mut out).expect("reads");
    assert_eq!((&out[..], mounted.chunk_member(&ChunkId::new(5, 0, ChunkKind::Package), &mut reader).is_none()), (&[3; 2][..], true));
    assert_eq!((mounted.chunk(&ChunkId::new(5, 0, ChunkKind::Package), &mut reader, &mut out), out.len()), (Ok(false), 0));
}
