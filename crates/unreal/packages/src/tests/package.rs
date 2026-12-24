// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::DEPARTING;
use crate::{Departures, Package, Refused};
use urtext_unreal_fixtures::{package, Export, Material};

fn two() -> Vec<Export> {
    vec![
        Export { class: -1, outer: 0, name: "T_Skin", flags: 0, data: vec![1, 2, 3] },
        Export { class: -2, outer: 1, name: "Provider", flags: 0x10, data: vec![4, 5] },
    ]
}

#[test]
fn a_package_names_its_exports_their_classes_and_outers_and_finds_their_bytes() {
    let (uasset, uexp) = package(&two(), 2, 522, None);
    let package = Package::read(&uasset, &Departures::STOCK).expect("reads");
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
    assert!(Package::read(&uasset, &DEPARTING).is_ok());
    assert_eq!(Package::read(&uasset, &Departures::STOCK).err(), Some(Refused::Version(0)));
    let (older, _) = package(&two(), 2, 510, None);
    assert_eq!(Package::read(&older, &DEPARTING).err(), Some(Refused::Version(510)));
    assert_eq!(Package::read(&[0; 64], &DEPARTING).err(), Some(Refused::Magic));
}

#[test]
fn only_the_packages_of_the_imports_of_a_class_are_listed() {
    let (uasset, _) = Material { class: "MaterialInstanceConstant", ..Material::default() }.package();
    let package = Package::read(&uasset, &DEPARTING).expect("reads");
    assert_eq!(package.imported_of("Texture2D"), ["/Game/Body/T_Hair_D", "/Game/Body/T_Hair_N_1"]);
}

#[test]
fn a_name_is_its_entry_in_the_name_map_and_a_number_after_it() {
    let exports = vec![Export { name: "T_Skin_1", ..two().remove(0) }, two().remove(1)];
    let (uasset, _) = package(&exports, 2, 522, None);
    let package = Package::read(&uasset, &Departures::STOCK).expect("reads");
    let [texture, provider] = package.exports() else { panic!("two exports") };
    let texts: Vec<&str> = package.name_texts().collect();
    assert_eq!((texts.len(), texts[texture.name.index()], texts[provider.name.index()]), (package.name_count(), "T_Skin", "Provider"));
    assert_eq!((texture.name.numbered(), provider.name.numbered(), package.spelled(texture.name)), (true, false, "T_Skin_1".to_string()));
}
