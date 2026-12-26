// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::io::{Error, ErrorKind};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::Arc;

use crate::files::PackageId;
use crate::shaders::ShaderLibrary;
use crate::{archives, All, Departures, Game, Keys, Mappings, Mounted, PakDepartures, ReadAt, Reference, Refused, StaticMesh, Texture, Worker};
use urtext_unreal_fixtures::{
    container, five_mappings, header_len, listing, package, pak, scripts, texture, Bulk, Bundle, Cooked, Engine, Export, File, Filed, Held, Packing, Shelved, Shelving, Shown, StillBuffers, StillMesh, BULK_START, FIVE_NAMES,
};

#[derive(Clone)]
struct Disk {
    bytes: Vec<u8>,
    read: Arc<AtomicU64>,
    failing: Arc<AtomicBool>,
}

impl Disk {
    fn holding(bytes: Vec<u8>) -> Disk {
        Disk { bytes, read: Arc::default(), failing: Arc::default() }
    }
}

impl ReadAt for Disk {
    fn read_at(&self, offset: u64, out: &mut [u8]) -> std::io::Result<()> {
        if self.failing.load(Relaxed) {
            return Err(Error::from(ErrorKind::ResourceBusy));
        }
        self.read.fetch_add(out.len() as u64, Relaxed);
        self.bytes.read_at(offset, out)
    }

    fn len(&self) -> u64 {
        ReadAt::len(&self.bytes)
    }
}

fn game(files: impl IntoIterator<Item = (String, Disk)>, departures: Departures) -> Game<Disk> {
    let mut mounted = Mounted::default();
    for archive in archives(files) {
        archive.open(&Keys::default(), PakDepartures::STOCK, &All).expect("opens");
        mounted.mount(archive);
    }
    Game::new(mounted, departures)
}

fn stored(path: &'static str, data: Vec<u8>) -> File {
    File { path, data, compressed: false, encrypted: None }
}

#[test]
fn a_paks_texture_gives_each_level_from_the_file_it_lies_in_and_reads_no_more_of_that_than_it_takes() {
    let levels = [
        (64, Bulk::Ubulk { at: 0, len: 9_000, fixed: false }),
        (32, Bulk::Ubulk { at: 9_000, len: 90, fixed: false }),
        (16, Bulk::Ubulk { at: 9_090, len: 40, fixed: false }),
        (8, Bulk::Inline(vec![5, 6, 7])),
        (4, Bulk::Optional(3)),
    ];
    let data = texture(false, None, &levels, false, header_len(1));
    let (uasset, uexp) = package(&[Export { class: -1, outer: 0, name: "T_Skin", flags: 0, data }], 1, 522, Some(BULK_START));
    let bulk: Vec<u8> = (0..9_130u32).map(|n| (n / 90) as u8).collect();
    let disk = Disk::holding(pak(&[stored("Game/T.Skin.uasset", uasset), stored("Game/T.Skin.uexp", uexp), stored("Game/T.Skin.ubulk", bulk)], false, None).bytes);
    let read = disk.read.clone();
    let (game, mut worker) = (game([("a.pak".into(), disk)], Departures::STOCK), Worker::default());
    let mut taken = |asked: &[usize]| {
        let mut loaded = game.package("game/t.skin.uasset", &mut worker).expect("reads").expect("held").load().expect("reads");
        let texture = loaded.package.find(Texture::read).expect("reads").expect("a texture");
        read.store(0, Relaxed);
        let levels: Vec<_> = asked.iter().map(|&n| loaded.streams.pixels(&texture.levels[n]).map(|level| level.map(<[u8]>::to_vec))).collect();
        (levels, read.load(Relaxed))
    };
    let small = [Ok(Some(vec![100; 90])), Ok(Some(vec![101; 40]))];
    let (whole, bytes) = taken(&[0, 1, 2, 3, 4, 1]);
    assert_eq!((whole[0].as_ref().expect("reads").as_ref().map(Vec::len), &whole[1..3], &whole[5]), (Some(9_000), &small[..], &small[0]));
    assert_eq!((&whole[3..5], bytes / 1_000), (&[Ok(Some(vec![5, 6, 7])), Ok(None)][..], 9), "the file is read once");
    let (parts, bytes) = taken(&[1, 1, 2, 1]);
    assert_eq!(parts, [&small[0], &small[0], &small[1], &small[0]].map(Clone::clone));
    assert!(bytes < 1_000, "{bytes}");
}

#[test]
fn a_file_whose_own_path_begins_as_a_games_name_does_is_read_by_that_path() {
    let (uasset, _) = package(&[Export { class: -1, outer: 0, name: "T_Skin", flags: 0, data: vec![] }], 1, 522, None);
    let game = game([("a.pak".into(), Disk::holding(pak(&[stored("/Game/Odd.uasset", uasset)], false, None).bytes))], Departures::STOCK);
    let path = game.files().packages()[0];
    assert!(path.starts_with('/'), "{path}");
    assert!(game.package(path, &mut Worker::default()).expect("reads").is_some());
}

#[test]
fn a_paks_package_with_no_objects_beside_it_is_refused_once_they_are_asked_for_and_one_not_held_is_none() {
    let (uasset, _) = package(&[Export { class: -1, outer: 0, name: "T_Skin", flags: 0, data: vec![] }], 1, 522, None);
    let (game, mut worker) = (game([("a.pak".into(), Disk::holding(pak(&[stored("Game/T.uasset", uasset)], false, None).bytes))], Departures::STOCK), Worker::default());
    assert!(game.package("Game/U.uasset", &mut worker).expect("reads").is_none());
    let opened = game.package("Game/T.uasset", &mut worker).expect("reads").expect("held");
    assert_eq!(opened.header.exports().len(), 1);
    assert_eq!(opened.load().err(), Some(Refused::Short));
}

const MESH: &str = "/Script/Engine/StaticMesh";
const HAIR: &str = "/Game/Body/MI_Hair";

fn shown(name: &'static str, class: &'static str, data: Vec<u8>) -> Shown {
    Shown { name, outer: Held::Nothing, class: Held::Script(class), public: Some(name), flags: 0, data }
}

// A mesh whose second level lies apart, `filler` bytes after it, and that level.
fn mesh(engine: Engine, release: Option<u8>, filler: usize) -> (Bundle, Vec<u8>) {
    let mesh = StillMesh::plain(release, &[StillBuffers::Inline, StillBuffers::Apart(0)]);
    let level = mesh.level_buffers();
    let top = Bundle {
        engine,
        path: "/Game/Body/Top",
        names: FIVE_NAMES.to_vec(),
        flags: 0x2000,
        packages: vec![HAIR],
        imports: vec![Held::Package(0, "Lace")],
        exports: vec![shown("Top", MESH, mesh.bytes()), shown("Rest", "/Script/Engine", vec![0; filler])],
        payloads: if engine < Engine::Five2 { vec![] } else { vec![(0, level.len() as u64, 0x1_0100, 0)] },
        ..Bundle::default()
    };
    (top, level)
}

// A container of a mesh and of the material it draws in.
fn shelf(engine: Engine, release: Option<u8>, filler: usize) -> [(String, Disk); 2] {
    let (top, level) = mesh(engine, release, filler);
    let hair = Bundle { engine, path: HAIR, exports: vec![shown("Lace", MESH, vec![])], ..Bundle::default() };
    let (five, names, load) = scripts(&["/Script/Engine", MESH]);
    let (kinds, version) = if engine == Engine::Four { ([2, 3, 10], 3) } else { ([1, 2, 6], 5) };
    let cooked = |id: u64, kind: u8, path, data| Cooked { id: [&id.to_le_bytes()[..], &[0, 0, 0, kind]].concat().try_into().expect("twelve"), path, data, compressed: true };
    let [top_id, hair_id] = ["/Game/Body/Top", HAIR].map(|path| PackageId::of(path).0);
    let mut chunks = vec![
        cooked(top_id, kinds[0], Some("Client/Content/Body/Top.uasset"), top.bytes()),
        cooked(top_id, kinds[1], Some("Client/Content/Body/Top.ubulk"), level),
        cooked(hair_id, kinds[0], Some("Client/Content/Body/MI_Hair.uasset"), hair.bytes()),
        cooked(77, kinds[2], None, listing(2, &[(top_id, &[hair_id])])),
    ];
    match engine {
        Engine::Four => chunks.extend([cooked(0, 7, None, load), cooked(0, 8, None, names)]),
        _ => chunks.push(cooked(0, 5, None, five)),
    }
    let (toc, mut parts) = container(&chunks, &Shelving { version, ..Shelving::default() });
    [("a.utoc".into(), Disk::holding(toc)), ("a.ucas".into(), Disk::holding(parts.remove(0)))]
}

const RELEASES: [(Engine, Option<u8>, i32); 6] =
    [(Engine::Four, None, 522), (Engine::Five0, Some(0), 1004), (Engine::Five2, Some(2), 1009), (Engine::Five3, Some(3), 1009), (Engine::Five4, Some(4), 1012), (Engine::Five6, Some(6), 1017)];

fn mapped(files: [(String, Disk); 2], unstated: i32) -> Game<Disk> {
    game(files, Departures { unstated: Some(unstated), ..Departures::STOCK }).with_mappings(Mappings::read(&five_mappings().bytes()).expect("reads"))
}

#[test]
fn a_containers_package_of_every_engine_reads_as_a_paks_does_its_classes_and_what_it_imports_named() {
    for (engine, release, version) in RELEASES {
        for filler in [0, 200_000] {
            let (game, mut worker) = (mapped(shelf(engine, release, filler), version), Worker::default());
            for _ in 0..2 {
                let opened = game.package("/game/Body/Top.Top", &mut worker).expect("reads").expect("held");
                assert_eq!(opened.header.exported(StaticMesh::CLASSES).map(|export| opened.header.spelled(export.name)).as_deref(), Some("Top"), "{engine:?}");
                assert!(matches!(opened.header.reference(-1), Some(Reference::Unlinked)), "{engine:?} names nothing it did not read");
                let mut loaded = opened.load().unwrap_or_else(|why| panic!("{engine:?} {filler}: {why}"));
                assert!(matches!(loaded.package.header().reference(-1), Some(Reference::Imported { package, name, .. }) if (&package[..], &name[..]) == (HAIR, "Lace")), "{engine:?}");
                let mesh = loaded.package.find(StaticMesh::read).unwrap_or_else(|why| panic!("{engine:?} {filler}: {why}")).expect("a mesh");
                for lod in &mesh.lods {
                    assert_eq!(loaded.streams.buffers(lod).map(|read| read.map(|read| read.vertex_count())), Ok(Some(3)), "{engine:?} {filler}");
                }
            }
        }
    }
}

#[test]
fn a_containers_package_is_refused_where_the_container_that_names_its_classes_is_not_mounted() {
    let packed = Bundle { engine: Engine::Five4, path: HAIR, exports: vec![shown("Lace", MESH, vec![])], ..Bundle::default() };
    let id = [&PackageId::of(HAIR).0.to_le_bytes()[..], &[0, 0, 0, 1]].concat().try_into().expect("twelve");
    let (toc, mut parts) = container(&[Cooked { id, path: Some("Client/Content/Body/MI_Hair.uasset"), data: packed.bytes(), compressed: false }], &Shelving::default());
    let game = game([("a.utoc".into(), Disk::holding(toc)), ("a.ucas".into(), Disk::holding(parts.remove(0)))], Departures::STOCK);
    assert_eq!(game.package(HAIR, &mut Worker::default()).err(), Some(Refused::NoScripts));
}

#[test]
fn a_package_whose_imports_take_more_to_name_than_any_games_do_is_refused_and_its_header_still_reads() {
    const PATHS: [&str; 6] = ["/Game/A", "/Game/B", "/Game/C", "/Game/D", "/Game/E", "/Game/F"];
    let engine = Engine::Five4;
    let cooked = |path: &'static str, file, data| Cooked { id: [&PackageId::of(path).0.to_le_bytes()[..], &[0, 0, 0, 1]].concat().try_into().expect("twelve"), path: Some(file), data, compressed: true };
    let (five, ..) = scripts(&["/Script/Engine", MESH]);
    for (imported, refused) in [(2, false), (6, true)] {
        let imports = (0..imported).map(|n| Held::Package(n, "Lace")).collect();
        let top = Bundle { engine, path: HAIR, packages: PATHS[..imported].to_vec(), imports, exports: vec![shown("Lace", MESH, vec![])], ..Bundle::default() };
        let mut chunks = vec![cooked(HAIR, "Client/Content/Body/MI_Hair.uasset", top.bytes()), Cooked { id: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 5], path: None, data: five.clone(), compressed: true }];
        for path in PATHS {
            chunks.push(cooked(path, path, Bundle { engine, path, exports: vec![shown("Lace", MESH, vec![0; 100_000])], ..Bundle::default() }.bytes()));
        }
        let (toc, mut parts) = container(&chunks, &Shelving { version: 5, apart: chunks.len(), ..Shelving::default() });
        let game = game([("a.utoc".into(), Disk::holding(toc)), ("a.ucas".into(), Disk::holding(parts.remove(0)))], Departures::STOCK);
        let loaded = game.package(HAIR, &mut Worker::default()).expect("reads").expect("held").load().map(|_| ());
        assert_eq!(loaded, if refused { Err(Refused::Layout("the headers of what a package imports")) } else { Ok(()) });
    }
}

#[test]
fn a_package_unreal_5_cooked_reads_from_a_pak_as_from_a_container_and_names_what_it_imports_at_once() {
    for (engine, release, version) in RELEASES.into_iter().skip(1) {
        let (top, level) = mesh(engine, release, 0);
        let (uasset, uexp) = top.filed(&Filed::of(version));
        let files = [("Client/Content/Body/Top.uasset", uasset), ("Client/Content/Body/Top.uexp", uexp), ("Client/Content/Body/Top.ubulk", level)];
        let disk = Disk::holding(pak(&files.map(|(path, data)| stored(path, data)), false, None).bytes);
        let game = game([("a.pak".into(), disk)], Departures::STOCK).with_mappings(Mappings::read(&five_mappings().bytes()).expect("reads"));
        let mut worker = Worker::default();
        let opened = game.package("Client/Content/Body/Top.uasset", &mut worker).expect("reads").expect("held");
        assert!(matches!(opened.header.reference(-1), Some(Reference::Imported { package, name, .. }) if (&package[..], &name[..]) == (HAIR, "Lace")), "{engine:?}");
        let mut loaded = opened.load().expect("reads");
        let mesh = loaded.package.find(StaticMesh::read).unwrap_or_else(|why| panic!("{engine:?}: {why}")).expect("a mesh");
        for lod in &mesh.lods {
            assert_eq!(loaded.streams.buffers(lod).map(|read| read.map(|read| read.vertex_count())), Ok(Some(3)), "{engine:?}");
        }
    }
}

#[test]
fn a_container_whose_files_fail_to_read_once_reads_the_next_time() {
    for (engine, release, version) in [RELEASES[0], RELEASES[1]] {
        let files = shelf(engine, release, 0);
        let failing = files[1].1.failing.clone();
        let (game, mut worker) = (mapped(files, version), Worker::default());
        failing.store(true, Relaxed);
        assert_eq!(game.package("Client/Content/Body/Top.uasset", &mut worker).err(), Some(Refused::Io(ErrorKind::ResourceBusy)));
        failing.store(false, Relaxed);
        let opened = game.package("Client/Content/Body/Top.uasset", &mut worker).expect("reads").expect("held");
        assert_eq!(opened.header.class(&opened.header.exports()[0]), Some("StaticMesh"));
    }
}

#[test]
fn a_shader_library_gives_a_maps_code_from_a_container_as_from_a_pak() {
    const PATH: &str = "Client/Content/ShaderArchive-Client.ushaderbytecode";
    let shaders: Vec<_> = (0..4u8).map(|n| (vec![n; 9_000 + usize::from(n)], 3)).collect();
    let of = Shelved { maps: vec![(vec![7; 20], vec![1, 3])], shaders: shaders.clone(), packing: Some(Packing::Oodle) };
    let (list, groups) = of.grouped(&[vec![0, 1], vec![2, 3]]);
    let chunk = |id, path, data| Cooked { id, path, data, compressed: false };
    let library = |groups: Vec<([u8; 12], Vec<u8>)>| {
        let mut chunks = vec![chunk([[5; 11].as_slice(), &[8]].concat().try_into().expect("twelve"), Some(PATH), list.clone())];
        chunks.extend(groups.into_iter().map(|(id, data)| chunk(id, None, data)));
        let (toc, mut parts) = container(&chunks, &Shelving::default());
        game([("a.utoc".into(), Disk::holding(toc)), ("a.ucas".into(), Disk::holding(parts.remove(0)))], Departures::STOCK)
    };
    let packed = game([("a.pak".into(), Disk::holding(pak(&[stored(PATH, of.filed())], false, None).bytes))], Departures::STOCK);
    let mut worker = Worker::default();
    for game in [packed, library(groups.clone())] {
        let mut code = game.shaders(PATH, &mut worker).expect("reads").expect("held");
        let (library, mut got) = (ShaderLibrary::read(&mut code).expect("reads"), Vec::new());
        library.fetch(&mut code, library.shaders(library.map(&[7; 20]).expect("held")), &mut |n, bytes| got.push((n, bytes.to_vec()))).expect("fetches");
        assert_eq!(got, [1, 3].map(|n| (n as u32, shaders[n].0.clone())));
        assert!(game.shaders("Client/Content/Other.ushaderbytecode", &mut worker).expect("reads").is_none());
    }
    let missing = library(groups[..1].to_vec());
    let mut code = missing.shaders(PATH, &mut worker).expect("reads").expect("held");
    let library = ShaderLibrary::read(&mut code).expect("reads");
    assert_eq!(library.fetch(&mut code, &[3], &mut |_, _| ()), Err(Refused::Layout("a group of shaders no container holds")));
}
