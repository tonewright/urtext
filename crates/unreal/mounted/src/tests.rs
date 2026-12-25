// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::{rank, Mounted, Reader};
use urtext_cursor::Ranges;
use urtext_iostore::{ChunkId, Container, Kind, PackageId};
use urtext_pak::{Departures, Keys, Pak};
use urtext_unreal_fixtures::{container, listing, pak, pak_deleting, Cooked, File, Shelving};

fn holding(path: &'static str, byte: u8) -> File {
    File { path, data: vec![byte; 20], compressed: true, encrypted: None }
}

#[test]
fn a_patch_mounts_over_every_other_container_and_a_higher_one_over_a_lower_whatever_the_case() {
    let mut names = ["pak10_P.pak", "pakchunk0_10_P.pak", "Pakchunk1.pak", "pakchunk0_2_p.PAK", "pakchunk0.utoc", "pakchunk0.pak"];
    names.sort_by_key(|name| rank(name));
    assert_eq!(names, ["pakchunk0.pak", "pakchunk0.utoc", "Pakchunk1.pak", "pak10_P.pak", "pakchunk0_2_p.PAK", "pakchunk0_10_P.pak"]);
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
    let (mut reader, mut out) = (Reader::default(), Vec::new());
    assert_eq!((mounted.stems(), mounted.holds("Game/Gone.uasset")), (vec!["Game/B", "Game/a"], false));
    assert_eq!((mounted.read("Game/b.uasset", &mut reader, &mut out), &out[..]), (Ok(true), &[9; 20][..]));
    assert_eq!((mounted.read("Game/b.uexp", &mut reader, &mut out), &out[..]), (Ok(true), &[1; 20][..]));
    assert_eq!((mounted.read("Game/Gone.uasset", &mut reader, &mut out), out.len()), (Ok(false), 0));
}

#[test]
fn a_container_mounts_beside_paks_its_files_read_and_deleted_as_theirs() {
    let cooked = |path, byte: u8| Cooked { id: [byte, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1], path: Some(path), data: vec![byte; 20], compressed: true };
    let base = pak(&[holding("Game/a.uasset", 1), holding("Game/c.ini", 2)], false, None);
    let (toc, parts) = container(&[cooked("Game/b.uasset", 3), cooked("Game/A.uasset", 4), cooked("Game/gone.uasset", 5)], &Shelving::default());
    let patch = pak_deleting(&[], &["Game/gone.uasset"], false, None);
    let opened = |bytes: &Vec<u8>| Pak::open(bytes, &Keys::default(), Departures::default(), &|_: &str| true).expect("opens");
    let mut mounted = Mounted::default();
    mounted.mount(base.bytes.clone(), opened(&base.bytes));
    mounted.mount_container(parts, Container::open(&toc, &Keys::default(), &|_: &str| true).expect("opens"));
    mounted.mount(patch.bytes.clone(), opened(&patch.bytes));
    let (mut reader, mut out) = (Reader::default(), Vec::new());
    assert_eq!(mounted.stems(), ["Game/b", "Game/A"]);
    for (path, byte) in [("Game/a.uasset", 4), ("Game/b.uasset", 3), ("Game/c.ini", 2)] {
        assert_eq!((mounted.read(path, &mut reader, &mut out), &out[..]), (Ok(true), &[byte; 20][..]), "{path}");
        let mut member = mounted.member(path, &mut reader).expect("held").expect("read");
        assert_eq!((member.len(), member.range(3, 5, &mut out), &out[..]), (20, Ok(()), &[byte; 5][..]), "{path}");
    }
    assert!(!mounted.holds("Game/gone.uasset"));
}

#[test]
fn a_chunk_is_the_last_containers_that_holds_it_and_what_a_package_imports_from_is_that_containers_word() {
    let holding = |byte: u8, imported: &[u64], listed: bool| {
        let chunk = |number: u8, kind: u8, data| Cooked { id: [number, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, kind], path: None, data, compressed: true };
        let header = if listed { listing(2, &[(4, imported)]) } else { vec![0; 40] };
        let (toc, parts) = container(&[chunk(4, 2, vec![byte; 20]), chunk(77, 10, header)], &Shelving { version: 3, ..Shelving::default() });
        (parts, Container::open(&toc, &Keys::default(), &|_: &str| true).expect("opens"))
    };
    let (package, mut mounted) = (ChunkId::new(4, 0, Kind::Package), Mounted::default());
    let (mut reader, mut out) = (Reader::default(), Vec::new());
    assert_eq!((mounted.chunk(&package, &mut reader, &mut out), mounted.imported(PackageId(4), &mut reader)), (Ok(false), Ok(None)));
    for (byte, imported, listed) in [(1, &[8, 9][..], true), (2, &[7], true), (3, &[], false)] {
        let (parts, container) = holding(byte, imported, listed);
        mounted.mount_container(parts, container);
        assert_eq!((mounted.chunk(&package, &mut reader, &mut out), &out[..]), (Ok(true), &[byte; 20][..]));
        for _ in 0..2 {
            assert_eq!(mounted.imported(PackageId(4), &mut reader), Ok(listed.then(|| imported.iter().copied().map(PackageId).collect())));
        }
    }
    mounted.chunk_member(&package, &mut reader).expect("held").range(3, 2, &mut out).expect("reads");
    assert_eq!((&out[..], mounted.chunk_member(&ChunkId::new(5, 0, Kind::Package), &mut reader).is_none()), (&[3; 2][..], true));
    assert_eq!((mounted.chunk(&ChunkId::new(5, 0, Kind::Package), &mut reader, &mut out), out.len()), (Ok(false), 0));
}
