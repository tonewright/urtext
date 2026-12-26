// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::DEPARTING;
use crate::versions::Versions;
use crate::{Departures, Header, Place, Reference, Refused};
use urtext_cursor::Cursor;
use urtext_unreal_fixtures::{package, Bundle, Engine, Export, Filed, Held, Material, Shown};

fn two() -> Vec<Export> {
    vec![
        Export { class: -1, outer: 0, name: "T_Skin", flags: 0, data: vec![1, 2, 3] },
        Export { class: -2, outer: 1, name: "Provider", flags: 0x10, data: vec![4, 5] },
    ]
}

#[test]
fn a_package_names_its_exports_their_classes_and_outers_and_finds_their_bytes() {
    let (uasset, uexp) = package(&two(), 2, 522, None);
    let package = Header::read(&uasset, &Departures::STOCK).expect("reads");
    let [texture, provider] = package.exports() else { panic!("two exports") };
    assert_eq!((package.class(texture), package.class(provider)), (Some("Texture2D"), Some("OodleTextureStorageProviderFactory")));
    assert_eq!((package.outer(texture), package.outer(provider)), (None, Some(0)));
    assert_eq!((package.text(texture.name), texture.is_default(), provider.is_default()), ("T_Skin", false, true));
    assert!(package.is(provider.name, "provider"));
    assert_eq!(package.data(provider, &uexp), Ok(&[4u8, 5][..]));
    assert_eq!(package.packages().filter(|path| path.starts_with('/')).collect::<Vec<_>>(), ["/Game/Body/MI_Hair"]);
}

#[test]
fn a_package_stating_no_version_is_read_at_the_one_its_departures_give_and_refused_where_they_give_none() {
    let (uasset, _) = package(&two(), 2, 0, None);
    assert!(Header::read(&uasset, &DEPARTING).is_ok());
    assert_eq!(Header::read(&uasset, &Departures::STOCK).err(), Some(Refused::Version(0)));
    let (older, _) = package(&two(), 2, 510, None);
    assert_eq!(Header::read(&older, &DEPARTING).err(), Some(Refused::Version(510)));
    assert_eq!(Header::read(&[0; 64], &DEPARTING).err(), Some(Refused::Magic));
}

#[test]
fn only_the_packages_of_the_imports_of_a_class_are_listed() {
    let (uasset, _) = Material { class: "MaterialInstanceConstant", ..Material::default() }.package();
    let package = Header::read(&uasset, &DEPARTING).expect("reads");
    assert_eq!(package.imported_of("Texture2D"), ["/Game/Body/T_Hair_D", "/Game/Body/T_Hair_N_1"]);
}

#[test]
fn a_name_is_its_entry_in_the_name_map_and_a_number_after_it() {
    let exports = vec![Export { name: "T_Skin_1", ..two().remove(0) }, two().remove(1)];
    let (uasset, _) = package(&exports, 2, 522, None);
    let package = Header::read(&uasset, &Departures::STOCK).expect("reads");
    let [texture, provider] = package.exports() else { panic!("two exports") };
    let texts: Vec<&str> = package.name_texts().collect();
    assert_eq!((texts.len(), texts[texture.name.index()], texts[provider.name.index()]), (package.name_count(), "T_Skin", "Provider"));
    assert_eq!((texture.name.numbered(), provider.name.numbered(), package.spelled(texture.name)), (true, false, "T_Skin_1".into()));
}

const TAGGED: u32 = 0;
const NAMELESS: u32 = 0x2000;
const RELEASED: [i32; 7] = [1004, 1008, 1009, 1012, 1013, 1017, 1018];

fn hats(flags: u32) -> Bundle {
    let shown = |name, outer, class, data| Shown { name, outer, class, public: None, flags: 0, data };
    Bundle {
        engine: Engine::Five4,
        packages: vec!["/Game/Hats/T_Felt"],
        imports: vec![Held::Package(0, "T_Felt"), Held::Script("/Script/Engine/Texture2D")],
        exports: vec![shown("Top", Held::Nothing, Held::Script("/Script/Engine/StaticMesh"), vec![1; 7]), shown("Ruban_Écru", Held::Export(0), Held::Script("/Script/Engine/Texture2D"), vec![2; 5])],
        flags,
        ..Bundle::default()
    }
}

fn read(uasset: &[u8]) -> Result<Header<'_>, Refused> {
    Header::read(uasset, &Departures::STOCK)
}

fn span(oldest: i32, newest: i32) -> Versions {
    let one = |version| Versions::told(version, true).expect("a version of Unreal 5");
    one(oldest).to(one(newest))
}

#[test]
fn a_paks_package_of_every_unreal_5_names_what_it_holds_and_imports_whether_it_states_its_version_or_not() {
    for (version, flags, stated) in RELEASED.into_iter().flat_map(|version| [(version, TAGGED, true), (version, TAGGED, false), (version, NAMELESS, true), (version, NAMELESS, false)]) {
        for (placed, celled) in [(false, false), (version == 1018, version >= 1017)] {
            let filed = Filed { version, placed, celled };
            let (uasset, uexp) = Bundle { stated: stated.then_some(version), ..hats(flags) }.filed(&filed);
            let package = read(&uasset).unwrap_or_else(|why| panic!("{filed:?} {flags:x}: {why}"));
            let [top, ribbon] = package.exports() else { panic!("two exports") };
            assert_eq!((package.path(), package.unversioned()), (Some("/Game/Hats/Top"), flags == NAMELESS), "{filed:?}");
            assert_eq!((package.text(top.name), package.class(top), package.outer(top)), ("Top", Some("StaticMesh"), None), "{filed:?}");
            assert_eq!((package.text(ribbon.name), package.class(ribbon), package.outer(ribbon)), ("Ruban_Écru", Some("Texture2D"), Some(0)), "{filed:?}");
            assert_eq!((package.data(top, &uexp), package.data(ribbon, &uexp)), (Ok(&[1; 7][..]), Ok(&[2; 5][..])), "{filed:?}");
            assert_eq!(package.reference(-1), Some(Reference::Imported { class: Some("Object".into()), package: "/Game/Hats/T_Felt".into(), name: "T_Felt".into() }), "{filed:?}");
            assert_eq!(package.packages().collect::<Vec<_>>(), ["/Game/Hats/T_Felt", "/Script/Engine"], "{filed:?}");
        }
    }
}

#[test]
fn a_paks_package_of_unreal_5_is_of_the_version_it_states_or_of_those_its_header_shows() {
    let of = |bundle: Bundle, version| read(&bundle.filed(&Filed::of(version)).0).map(|package| package.versions);
    assert_eq!(RELEASED.map(|version| of(hats(TAGGED), version)), [(1004, 1004), (1008, 1008), (1009, 1009), (1012, 1013), (1012, 1013), (1017, 1017), (1018, 1018)].map(|(oldest, newest)| Ok(span(oldest, newest))));
    assert_eq!(RELEASED.map(|version| of(hats(NAMELESS), version)), [(1004, 1004), (1008, 1008), (1009, 1013), (1009, 1013), (1009, 1013), (1017, 1017), (1018, 1018)].map(|(oldest, newest)| Ok(span(oldest, newest))));
    let paid = |flags| Bundle { payloads: vec![(0, 4, 0x1_0100, 0)], ..hats(flags) };
    assert_eq!([1009, 1012, 1013].map(|version| of(paid(NAMELESS), version)), [(1009, 1012), (1009, 1012), (1013, 1013)].map(|(oldest, newest)| Ok(span(oldest, newest))), "5.5 lists its payloads otherwise");
    assert_eq!(of(Bundle { exports: vec![], ..hats(TAGGED) }, 1012), Ok(span(1009, 1013)), "no export tells");
    for version in RELEASED {
        assert_eq!(of(Bundle { stated: Some(version), ..paid(NAMELESS) }, version), Ok(span(version, version)));
    }
    let stating = |version| of(Bundle { stated: Some(version), ..hats(NAMELESS) }, version);
    assert_eq!([stating(1003), stating(1019)], [Err(Refused::Version(1003)), Err(Refused::Version(1019))]);
}

#[test]
fn a_version_its_departures_give_a_package_of_unreal_5_is_taken_where_its_header_could_be_of_it_and_refused_otherwise() {
    let of = |version, unstated| {
        let (uasset, _) = Bundle { payloads: vec![(0, 4, 0x1_0100, 0)], ..hats(NAMELESS) }.filed(&Filed::of(version));
        Header::read(&uasset, &Departures { unstated: Some(unstated), ..Departures::STOCK }).map(|package| package.versions)
    };
    for (cooked, given) in RELEASED.into_iter().flat_map(|cooked| RELEASED.map(|given| (cooked, given))) {
        let alike = cooked == given || [cooked, given].iter().all(|version| (1009..=1013).contains(version));
        assert_eq!(of(cooked, given), if alike { Ok(span(given, given)) } else { Err(Refused::Layout("a package's summary")) }, "{cooked} as {given}");
    }
    let (stating, _) = Bundle { stated: Some(1012), ..hats(NAMELESS) }.filed(&Filed::of(1012));
    assert!(Header::read(&stating, &Departures { unstated: Some(1019), ..Departures::STOCK }).is_ok(), "it needs none given");
    assert_eq!((of(1018, 522), of(1018, 1019)), (Ok(span(1018, 1018)), Err(Refused::Version(1019))), "an Unreal 4 says nothing of an Unreal 5");
}

#[test]
fn a_paks_package_of_unreal_5_that_is_cut_anywhere_or_of_no_release_or_an_editors_is_refused() {
    for version in RELEASED {
        let (whole, _) = Bundle { payloads: vec![(0, 4, 0x1_0100, 0)], ..hats(NAMELESS) }.filed(&Filed::of(version));
        // Before 5.2 it ends with a map no reader needs.
        let end = if version < 1009 { whole.len() - 8 } else { whole.len() };
        (0..end).for_each(|len| assert!(read(&whole[..len]).is_err(), "{version} at {len}"));
        assert!(read(&whole).is_ok());
    }
    let spoilt = |stated: Option<i32>, version, spoil: &dyn Fn(&mut Vec<u8>)| {
        let (mut uasset, _) = Bundle { stated, ..hats(NAMELESS) }.filed(&Filed::of(version));
        spoil(&mut uasset);
        read(&uasset).err()
    };
    assert_eq!(spoilt(None, 1006, &|_| ()), Some(Refused::Layout("a package's summary")), "a summary of 5.0's, and exports of none");
    assert_eq!(spoilt(Some(1018), 1018, &|uasset| uasset[4] = 0xf8), Some(Refused::Layout("a package's version")), "in the older form of a file");
    assert_eq!(spoilt(None, 1013, &|uasset| { let at = uasset.windows(12).position(|held| held == [0xff; 12]).expect("no payloads"); uasset[at + 8..at + 12].fill(0) }), None, "no table lies at its start");
    let flags = |uasset: &[u8]| uasset.windows(4).position(|held| held == [0, 0x20, 0, 0x80]).expect("its flags");
    assert_eq!(spoilt(Some(1013), 1013, &|uasset| { let at = flags(uasset); uasset[at + 3] = 0 }), Some(Refused::unsupported("a package Unreal 5 keeps for its editor")));
    // Where its exports begin, past its flags, its names, its paths and its texts, a byte further than its imports end.
    assert_eq!(spoilt(Some(1018), 1018, &|uasset| { let at = flags(uasset) + 4 + 3 * 8 + 4; uasset[at] += 1 }), Some(Refused::Layout("a package's imports")));
}

#[test]
fn a_path_an_object_names_by_its_place_in_its_packages_list_is_refused_and_only_unreal_5_states_the_packages_own() {
    let (mut uasset, _) = Bundle { exports: vec![], ..hats(NAMELESS) }.filed(&Filed::of(1012));
    assert!(!read(&uasset).expect("reads").paths_listed);
    let at = uasset.windows(4).position(|held| held == [0, 0x20, 0, 0x80]).expect("its flags") + 4 + 8;
    uasset[at] = 1;
    let listing = read(&uasset).expect("reads");
    let mut path = Cursor::new(&[0; 64]);
    assert_eq!(crate::value::Walk::passing(&listing).soft(&mut path).err(), Some(Refused::unsupported("a path its package lists in its header")));
    let (uasset, _) = package(&two(), 2, 522, None);
    assert_eq!(read(&uasset).expect("reads").path(), None);
}

#[test]
fn a_payload_a_paks_package_lists_in_its_header_is_found_by_its_number() {
    for version in [1009, 1012, 1013, 1018] {
        let payloads = vec![(64, 4, 0x1_0100, 0), (8, 4, 0x1_0800, 0), (100_000, 4, 0x1_0001, 0), (8, 4, 0x1_0100, 3)];
        let (uasset, _) = Bundle { payloads, ..hats(NAMELESS) }.filed(&Filed::of(version));
        let package = read(&uasset).expect("reads");
        let place = |n: i32| crate::bulk::bulk(&mut Cursor::new(&n.to_le_bytes()), &package, 0);
        assert_eq!([place(0), place(1), place(-1)], [Ok(Place::Ubulk(64, 4)), Ok(Place::Uptnl(8, 4)), Ok(Place::Absent)], "{version}");
        assert_eq!([place(2), place(4)], [Err(Refused::Layout("a payload's place")), Err(Refused::Layout("a payload's number"))], "{version}");
        assert_eq!(place(3), if version >= 1013 { Err(Refused::unsupported("a payload in a numbered file")) } else { Ok(Place::Ubulk(8, 4)) }, "{version}");
    }
}
