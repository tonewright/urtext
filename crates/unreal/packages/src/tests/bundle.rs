// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::{Package, Departures, Header, PackageId, Place, Reference, Refused, Scripts, Shared};
use urtext_unreal_fixtures::{scripts, Bundle, Engine, Held, Shown};

const OBJECTS: [&str; 4] = ["/Script/Engine", "/Script/Engine/Texture2D", "/Script/Engine/Default__Texture2D=/Script/Engine/Texture2D", "/Script/Engine/Default__Texture2D/Inner_2=/Script/Engine/Texture2D"];
const PACKAGES: [&str; 2] = ["/Game/Hats/T_Felt", "/Game/Hats/Trim"];

fn shown(name: &'static str, outer: Held, class: Held, data: Vec<u8>) -> Shown {
    Shown { name, outer, class, public: Some(name), flags: 0, data }
}

fn top(engine: Engine) -> Bundle {
    let texture = Held::Script("/Script/Engine/Texture2D");
    Bundle {
        engine,
        packages: PACKAGES.to_vec(),
        imports: vec![Held::Nothing, Held::Script(OBJECTS[0]), texture, Held::Package(0, "T_Felt"), Held::Package(1, "Lace"), Held::Script("/Script/Engine/Default__Texture2D"), Held::Script("/Script/Engine/Default__Texture2D/Inner_2")],
        exports: vec![shown("Top", Held::Nothing, texture, vec![1; 7]), shown("Ruban_Écru", Held::Export(0), Held::Package(1, "Lace"), vec![2; 5])],
        ..Bundle::default()
    }
}

fn read<'a>(bytes: &'a [u8], scripts: &'a Scripts, imported: &'a [PackageId]) -> Header<'a> {
    Header::in_container(bytes, Shared { scripts: Some(scripts), imported: Some(imported.to_vec()) }, &Departures::STOCK).expect("reads")
}

fn imported<'a>(class: Option<&'a str>, package: &'a str, name: &'a str) -> Option<Reference<'a>> {
    Some(Reference::Imported { class: class.map(Into::into), package: package.into(), name: name.into() })
}

#[test]
fn a_containers_package_of_every_engine_names_its_exports_their_classes_and_outers_and_finds_their_bytes() {
    let (five, names, load) = scripts(&OBJECTS);
    let ids = PACKAGES.map(PackageId::of);
    for engine in Engine::ALL {
        let scripts = if engine == Engine::Four { Scripts::read_apart(&names, &load) } else { Scripts::read(&five) }.expect("reads");
        let bytes = top(engine).bytes();
        let package = read(&bytes, &scripts, &ids);
        let [top, ribbon] = package.exports() else { panic!("two exports") };
        assert_eq!((package.path(), package.text(top.name), package.text(ribbon.name)), (Some("/Game/Hats/Top"), "Top", "Ruban_Écru"), "{engine:?}");
        assert_eq!((package.data(top, &bytes), package.data(ribbon, &bytes)), (Ok(&[1; 7][..]), Ok(&[2; 5][..])), "{engine:?}");
        assert_eq!((package.outer(top), package.outer(ribbon)), (None, Some(0)), "{engine:?}");
        assert_eq!((package.class(top), package.class(ribbon)), (Some("Texture2D"), None), "{engine:?}");
        assert_eq!((scripts.len(), package.unlinked()), (4, ids.to_vec()), "{engine:?}");
        let package = Package::new(package, &bytes);
        let seen: Vec<_> = package.objects().map(|object| (object.number(), object.name(), object.outer().map(|outer| outer.name()), object.data())).collect();
        assert_eq!(seen, [(0, "Top".into(), None, Ok(&[1; 7][..])), (1, "Ruban_Écru".into(), Some("Top".into()), Ok(&[2; 5][..]))], "{engine:?}");
        assert!(package.object(2).is_none());
    }
}

#[test]
fn an_import_is_named_by_the_engines_objects_by_the_name_of_its_package_and_by_the_package_that_exports_it() {
    let (five, names, load) = scripts(&OBJECTS);
    let ids = PACKAGES.map(PackageId::of);
    for engine in Engine::ALL {
        let scripts = if engine == Engine::Four { Scripts::read_apart(&names, &load) } else { Scripts::read(&five) }.expect("reads");
        let bytes = top(engine).bytes();
        let mut package = read(&bytes, &scripts, &ids);
        assert_eq!([-1, -2].map(|n| package.reference(n)), [None, None], "nothing, and a package");
        assert_eq!(package.reference(-3), imported(None, "/Script/Engine", "Texture2D"));
        assert_eq!(package.reference(-6), imported(Some("Texture2D"), "/Script/Engine", "Default__Texture2D"));
        assert_eq!(package.reference(-7), imported(None, "/Script/Engine", "Inner_2"), "whose class its entry does not say");
        let stated = engine >= Engine::Five3;
        assert_eq!(package.reference(-4), if stated { imported(None, PACKAGES[0], "T_Felt") } else { Some(Reference::Unlinked) }, "{engine:?}");
        assert_eq!(package.reference(-5), Some(Reference::Unlinked), "{engine:?}");
        assert_eq!((package.imports().count(), package.imports().nth(1)), (5, package.reference(-4)), "{engine:?}");
        assert_eq!(package.packages().count(), if stated { 3 } else { 1 }, "{engine:?}");

        for path in PACKAGES {
            let held = Bundle { engine, path, exports: vec![shown("Lace", Held::Nothing, Held::Script(OBJECTS[1]), vec![]), shown("T_Felt", Held::Nothing, Held::Script(OBJECTS[1]), vec![])], ..Bundle::default() }.bytes();
            package.link(PackageId::of(path), &read(&held, &scripts, &[]));
        }
        assert_eq!(package.reference(-4), imported(Some("Texture2D"), PACKAGES[0], "T_Felt"), "{engine:?}");
        assert_eq!(package.reference(-5), imported(Some("Texture2D"), PACKAGES[1], "Lace"), "{engine:?}");
        assert_eq!((package.class(&package.exports()[1]), package.unlinked(), package.imported_of("texture2d")), (Some("Lace"), vec![], [PACKAGES[0], PACKAGES[1], "/Script/Engine"].map(Into::into).to_vec()), "{engine:?}");
        assert_eq!(package.packages().collect::<Vec<_>>(), ["/Script/Engine", PACKAGES[0], PACKAGES[1]], "{engine:?}");
    }
}

#[test]
fn a_payload_is_found_by_its_place_in_the_header_or_where_its_object_states_it() {
    let scripts = Scripts::default();
    let stated = |flags: u32, offset: i64| [&flags.to_le_bytes()[..], &[4, 0, 0, 0, 4, 0, 0, 0], &offset.to_le_bytes()].concat();
    for engine in Engine::ALL {
        let tabled = engine >= Engine::Five2;
        // An offset may count from the end of the cooked exports: the header is 1,000 bytes and the one export 60.
        let of = if tabled { [1i32, 0, 2, 3, -1].map(|n| n.to_le_bytes().to_vec()).concat() } else { [stated(0x1_0100, 64), stated(0x100, 64 - 1_060), stated(0x1, 0)].concat() };
        let bytes = Bundle { engine, exports: vec![shown("Top", Held::Nothing, Held::Nothing, of.clone())], payloads: vec![(64, 4, 0x1_0100, 0), (64, 4, 0x1_0100, 0), (8, 4, 0x1_0100, 3)], ..Bundle::default() }.bytes();
        let package = read(&bytes, &scripts, &[]);
        let mut c = urtext_cursor::Cursor::new(&of);
        let mut place = || crate::bulk::bulk(&mut c, &package, 0);
        assert_eq!([place(), place()], [Ok(Place::Ubulk(64, 4)), Ok(Place::Ubulk(64, 4))], "{engine:?}");
        assert_eq!(place(), Err(if tabled { Refused::unsupported("a payload in a numbered bulk data file") } else { Refused::Malformed("a payload's place") }), "{engine:?}");
        if tabled {
            assert_eq!([place(), place()], [Err(Refused::Malformed("a payload's number")), Ok(Place::Absent)], "{engine:?}");
        }
    }
}

#[test]
fn an_engines_version_is_the_packages_own_then_its_departures_then_what_its_header_shows() {
    let given = Departures { unstated: Some(1013), ..Departures::STOCK };
    let version = |engine, stated, departures| {
        let bytes = Bundle { engine, stated, ..Bundle::default() }.bytes();
        Header::in_container(&bytes, Shared::default(), departures).map(|package| package.versions.oldest())
    };
    assert_eq!(Engine::ALL.map(|engine| version(engine, None, &Departures::STOCK)), [522, 1004, 1009, 1009, 1012, 1017].map(Ok));
    assert_eq!([version(Engine::Five4, None, &given), version(Engine::Four, None, &given)], [Ok(1013), Ok(522)]);
    for engine in &Engine::ALL[1..] {
        assert_eq!(version(*engine, Some(1016), &given), Ok(1016), "{engine:?}");
        assert_eq!(version(*engine, Some(1019), &given), Err(Refused::Version(1019)), "{engine:?}");
    }
}

#[test]
fn a_containers_package_cut_anywhere_or_naming_what_it_does_not_hold_is_refused() {
    for engine in Engine::ALL {
        let bytes = top(engine).bytes();
        let whole = Header::in_container(&bytes, Shared::default(), &Departures::STOCK).expect("reads").exports().iter().map(|export| export.start).min().expect("exports") as usize;
        for len in 0..whole {
            assert!(Header::in_container(&bytes[..len], Shared::default(), &Departures::STOCK).is_err(), "{engine:?} at {len}");
        }
        let mut named = bytes.clone();
        named[if engine == Engine::Four { 0 } else { 8 }] = 9;
        assert_eq!(Header::in_container(&named, Shared::default(), &Departures::STOCK).err(), Some(Refused::Malformed("a name")), "{engine:?}");
    }
}

#[test]
fn a_list_of_the_engines_objects_that_counts_more_than_it_holds_is_refused() {
    assert_eq!(Scripts::read(&[0, 0, 0, 0, 9, 0, 0, 0]).err(), Some(Refused::Malformed("a count")));
}

#[test]
fn a_package_imported_from_twice_is_listed_once_and_linked_for_both() {
    let (id, scripts) = (PackageId::of(PACKAGES[0]), Scripts::default());
    let twice = [id; 2];
    let imports = || vec![Held::Package(0, "Lace"), Held::Package(1, "Lace"), Held::Package(1, "Lace")];
    for engine in Engine::ALL {
        let bytes = Bundle { engine, packages: vec![PACKAGES[0]; 2], imports: imports(), ..Bundle::default() }.bytes();
        let held = Bundle { engine, path: PACKAGES[0], exports: vec![shown("Lace", Held::Nothing, Held::Nothing, vec![])], ..Bundle::default() }.bytes();
        let mut package = read(&bytes, &scripts, &twice);
        assert_eq!(package.unlinked(), [id], "{engine:?}");
        package.link(id, &read(&held[..Header::header_len(&held[..Header::STARTS]).expect("states it") as usize], &scripts, &[]));
        assert_eq!((package.unlinked(), package.imports().collect::<Vec<_>>()), (vec![], vec![imported(None, PACKAGES[0], "Lace").unwrap(); 3]), "{engine:?}");
    }
}

#[test]
fn an_import_of_a_package_or_a_hash_not_listed_is_refused_where_the_list_is_there_to_tell() {
    for engine in &Engine::ALL[1..] {
        let bytes = top(*engine).bytes();
        let scripts = Scripts::default();
        let open = |imported: Option<&[PackageId]>| Header::in_container(&bytes, Shared { scripts: Some(&scripts), imported: imported.map(<[_]>::to_vec) }, &Departures::STOCK).map(|package| package.unlinked().len());
        let stated = *engine >= Engine::Five3;
        assert_eq!(open(None), Ok(if stated { 2 } else { 0 }), "{engine:?}");
        assert_eq!(open(Some(&[PackageId(4)])), if stated { Ok(2) } else { Err(Refused::Malformed("an imported object")) }, "{engine:?}");
    }
}

#[test]
fn a_header_of_the_next_engine_is_refused_however_it_tells() {
    let bytes = Bundle { engine: Engine::Five6, stated: Some(1016), ..Bundle::default() }.bytes();
    let open = |bytes: &[u8]| Header::in_container(bytes, Shared::default(), &Departures::STOCK).err();
    let mut newer = bytes.clone();
    newer[52] = 4;
    assert_eq!((open(&bytes), open(&newer)), (None, Some(Refused::Version(4))));
    let untabled = Bundle { engine: Engine::Five6, tabled: false, ..Bundle::default() }.bytes();
    assert_eq!(open(&untabled), Some(Refused::unsupported("a package that lists its payloads after its exports")));
}

#[test]
fn names_spelled_over_and_over_by_a_files_objects_are_refused_before_they_multiply() {
    let long: &str = &"n".repeat(1_000);
    let paths: Vec<String> = (0..400).map(|n| format!("/Script/{long}_{n}")).collect();
    let mut objects = Vec::new();
    for n in 0..400u32 {
        objects.extend([[0u32, n + 2, n, 0].map(u32::to_le_bytes).concat(), vec![0xff; 16]].concat());
    }
    let (_, names, _) = scripts(&[&paths[0]]);
    let load = [&400i32.to_le_bytes()[..], &objects].concat();
    assert_eq!(Scripts::read_apart(&names, &load).err(), Some(Refused::Malformed("the total size of an object's names")));
}
