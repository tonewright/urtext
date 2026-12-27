// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::{archives, is_archive, All, ChunkId, PakDepartures, Keys, ChunkKind, Mounted, PackageId, Reader, Refused};
use urtext_cursor::Ranges;
use urtext_unreal_fixtures::{container, listing, pak, pak_deleting, Cooked, File, Shelving};

type Files = Vec<(String, Vec<u8>)>;

fn mounted(folders: Vec<Files>) -> Mounted<Vec<u8>> {
    let mut mounted = Mounted::default();
    for archive in folders.into_iter().flat_map(archives) {
        archive.open(&Keys::default(), PakDepartures::STOCK, &All).expect("opens");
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
    assert_eq!(ranked.iter().map(|archive| archive.patch()).collect::<Vec<_>>(), [None, None, None, Some(0), Some(2), Some(10)]);
    assert_eq!(names.map(is_archive), [true, true, true, true, true, true, false, false, true]);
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
    let cooked = |path, byte: u8| Cooked::of(byte.into(), 1, Some(path), vec![byte; 20]);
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
    let cooked = |path, byte: u8| Cooked::of(byte.into(), 1, Some(path), vec![byte; 70_000]);
    let files = shelved("pakchunk0", &[cooked("Game/a.uasset", 1), cooked("Game/b.uasset", 2)], &Shelving { part: 1 << 17, ..Shelving::default() });
    assert_eq!(files.len(), 3);
    let (mut reader, mut out) = (Reader::default(), Vec::new());
    assert_eq!((mounted(vec![files.clone()]).read("Game/b.uasset", &mut reader, &mut out), out), (Ok(true), vec![2; 70_000]));
    let short = archives(files.into_iter().filter(|(name, _)| !name.contains("_s1"))).remove(0);
    assert_eq!(short.open(&Keys::default(), PakDepartures::STOCK, &All), Err(Refused::Missing("pakchunk0_s1.ucas".into())));
    let mut mounted = Mounted::default();
    mounted.mount(short);
    assert_eq!(mounted.paths().count(), 0);
}

#[test]
fn a_container_named_as_anothers_second_part_keeps_its_own_file() {
    let cooked = |path, byte: u8| [Cooked::of(byte.into(), 1, Some(path), vec![byte; 20])];
    let files = [shelved("a", &cooked("Game/a.uasset", 1), &Shelving::default()), shelved("a_s1", &cooked("Game/b.uasset", 2), &Shelving::default())].concat();
    let (mounted, mut out) = (mounted(vec![files]), Vec::new());
    assert_eq!((mounted.read("Game/b.uasset", &mut Reader::default(), &mut out), out), (Ok(true), vec![2; 20]));
}

#[test]
fn a_chunk_is_the_last_containers_that_holds_it_and_what_a_package_imports_from_is_that_containers_word() {
    let holding = |byte: u8, imported: &[u64], listed: bool| {
        let chunk = |number: u8, kind: u8, data| Cooked::of(number.into(), kind, None, data);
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

#[test]
fn what_is_read_once_is_kept_an_error_too_but_not_a_source_that_failed() {
    let lock = std::sync::OnceLock::new();
    let failed = Refused::Io(std::io::ErrorKind::ResourceBusy);
    assert_eq!(crate::read_once(&lock, || Err(failed.clone())), Err(failed));
    assert_eq!(crate::read_once(&lock, || Ok(Some(1))), Ok(Some(&1)));
    assert_eq!(crate::read_once(&lock, || panic!("read twice")), Ok(Some(&1)));
    let lock = std::sync::OnceLock::<Result<Option<u8>, _>>::new();
    assert_eq!(crate::read_once(&lock, || Err(Refused::Magic)), Err(Refused::Magic));
    assert_eq!(crate::read_once(&lock, || panic!("read twice")), Err(Refused::Magic));
}

#[test]
fn a_package_is_found_by_the_name_the_game_gives_it_in_whichever_folder_that_lies_in_and_what_is_mounted_later_too() {
    let of = |paths: &[&'static str]| pak(&paths.iter().map(|&path| File { path, data: vec![1], compressed: false, encrypted: None }).collect::<Vec<_>>(), false, None).bytes;
    let mut mounted = Mounted::default();
    let mount = |mounted: &mut Mounted<Vec<u8>>, name: &str, paths: &[&'static str]| {
        let archive = archives([(name.to_string(), of(paths))]).remove(0);
        archive.open(&Keys::default(), PakDepartures::STOCK, &All).expect("opens");
        mounted.mount(archive);
    };
    mount(&mut mounted, "a.pak", &["Client/Content/Body/T_Hair.uasset", "Client/Content/Maps/Town.umap", "Client/Plugins/Fx/Content/T_Fx.uasset", "Engine/Content/T_Grey.uasset", "Client/Config/A.uasset"]);
    let named = ["/Game/Body/T_Hair", "/game/body/t_hair.T_Hair", "/Game/Maps/Town", "/Fx/T_Fx", "/Engine/T_Grey"];
    let paths = ["Client/Content/Body/T_Hair.uasset", "Client/Content/Body/T_Hair.uasset", "Client/Content/Maps/Town.umap", "Client/Plugins/Fx/Content/T_Fx.uasset", "Engine/Content/T_Grey.uasset"];
    assert_eq!(named.map(|name| mounted.package_named(name)), paths.map(Some));
    for none in ["/Game/Body/T_Skin", "/Config/A", "Client/Content/Body/T_Hair", "/Game", "", "/Script/Engine", "/More/T_New"] {
        assert_eq!(mounted.package_named(none), None, "{none}");
    }
    mount(&mut mounted, "b.pak", &["Client/Plugins/More/Content/T_New.uasset"]);
    assert_eq!(mounted.package_named("/More/T_New"), Some("Client/Plugins/More/Content/T_New.uasset"));
    mount(&mut mounted, "c.pak", &["Engine/Plugins/Fx/Content/T_Fx.uasset", "engine/plugins/Low/content/T_Low.uasset", "Engine/Plugins/Fx/Content/T_Own.uasset", "Client/Content/v1.2/T_A.uasset"]);
    let named = ["/Fx/T_Fx", "/Fx/T_Own", "/Low/T_Low"].map(|name| mounted.package_named(name));
    assert_eq!(named, [Some(paths[3]), Some("Engine/Plugins/Fx/Content/T_Own.uasset"), Some("engine/plugins/Low/content/T_Low.uasset")], "the project's before the engine's");
    assert_eq!(["/Game/v1.2/T_A", "/Game/v1.2/T_A.T_A:Inner"].map(|name| mounted.package_named(name)), [Some("Client/Content/v1.2/T_A.uasset"); 2]);
}
