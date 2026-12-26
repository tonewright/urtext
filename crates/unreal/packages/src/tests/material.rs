// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use urtext_unreal_fixtures::{nameless, scripts, Bundle, Engine, Filed, Master, Material, Named, Typed};
use super::DEPARTING;
use crate::{Departures, Mappings, Material as Read, Header, Package, Reference, Refused, Scripts, Shared, TextureParameter, Switch};

fn read(material: Material) -> Option<Read> {
    let (uasset, uexp) = material.package();
    let package = Package::new(Header::read(&uasset, &DEPARTING).expect("reads"), &uexp);
    package.find(Read::read).expect("its properties read")
}

fn instance() -> Material {
    Material { class: "MaterialInstanceConstant", ..Material::default() }
}

fn imported<'a>(class: &'a str, package: &'a str, name: &'a str) -> Option<Reference<'a>> {
    Some(Reference::Imported { class: Some(class.into()), package: package.into(), name: name.into() })
}

#[test]
fn a_landscapes_instance_is_read_as_any_other() {
    let read = read(Material { class: "LandscapeMaterialInstanceConstant", parent: -2, ..Material::default() }).expect("an instance");
    assert_eq!(read.parent, imported("MaterialInstanceConstant", "/Game/Body/MI_Base", "MI_Base"));
}

#[test]
fn an_instance_names_its_parent_and_each_texture_by_its_parameter_through_the_packages_they_lie_in_numbers_kept() {
    for named in [Named::Info, Named::Bare] {
        let read = read(Material { parent: -2, textures: vec![("BaseColor", -4), ("NormalMap", -6), ("BaseColor", 0)], named, ..instance() }).expect("an instance");
        assert_eq!((read.parent, read.master), (imported("MaterialInstanceConstant", "/Game/Body/MI_Base", "MI_Base"), false));
        assert_eq!(read.textures, [
            TextureParameter { name: "BaseColor".into(), texture: imported("Texture2D", "/Game/Body/T_Hair_D", "T_Hair_D") },
            TextureParameter { name: "NormalMap".into(), texture: imported("Texture2D", "/Game/Body/T_Hair_N_1", "T_Hair_N_1") },
            TextureParameter { name: "BaseColor".into(), texture: None },
        ]);
    }
}

#[test]
fn an_instance_keeps_each_static_switch_it_overrides_and_passes_over_one_it_does_not() {
    let read = read(Material { switches: vec![("BaseColor", true, true), ("NormalMap", false, true), ("basecolor", true, false)], ..instance() }).expect("an instance");
    assert_eq!(read.switches, [Switch { name: "BaseColor".into(), on: true }, Switch { name: "NormalMap".into(), on: false }]);
    assert_eq!(read.parent, None);
}

#[test]
fn a_reference_names_an_export_by_its_number_and_nothing_outside_the_maps() {
    let (uasset, _) = instance().package();
    let package = Header::read(&uasset, &DEPARTING).expect("reads");
    assert_eq!([1, 0, 2, -8].map(|index| package.reference(index)), [Some(Reference::Exported(0)), None, None, None]);
}

#[test]
fn texture_parameters_stated_as_anything_but_structs_are_refused() {
    let (uasset, uexp) = Material { textures: vec![("BaseColor", -4)], misstated: true, ..instance() }.package();
    let package = Package::new(Header::read(&uasset, &DEPARTING).expect("reads"), &uexp);
    assert_eq!(package.find(Read::read), Err(Refused::Layout("an array of structs")));
}

#[test]
fn a_package_exporting_neither_an_instance_nor_a_material_is_not_one() {
    let holds = |material: Material| {
        let (uasset, _) = material.package();
        Header::read(&uasset, &DEPARTING).expect("reads").exported(Read::CLASSES).is_some()
    };
    assert_eq!((holds(instance()), holds(Material { class: "Material", ..Material::default() }), holds(Material { class: "Texture2D", ..Material::default() })), (true, true, false));
    assert_eq!(read(Material { class: "Texture2D", parent: -2, ..Material::default() }), None);
}

#[test]
fn a_material_overrides_nothing_binds_each_texture_parameters_default_by_its_third_entry_and_is_refused_where_they_differ_in_number() {
    let master = |cached| read(Material { class: "Material", parent: -2, textures: vec![("BaseColor", -4)], cached, ..Material::default() }).expect("a material");
    let read = master(Some((vec!["Roughness"], vec![("BaseColor", -4), ("NormalMap", 0)])));
    assert_eq!((read.parent, read.master), (None, true));
    assert_eq!(read.textures, [TextureParameter { name: "BaseColor".into(), texture: imported("Texture2D", "/Game/Body/T_Hair_D", "T_Hair_D") }, TextureParameter { name: "NormalMap".into(), texture: None }]);
    assert_eq!(master(Some((vec!["Roughness"], vec![("NormalMap", -6)]))).textures, [TextureParameter { name: "NormalMap".into(), texture: imported("Texture2D", "/Game/Body/T_Hair_N_1", "T_Hair_N_1") }]);
    assert_eq!(master(None), Read { master: true, ..Read::default() });
    let unnamed = Material { class: "Material", cached: Some((vec!["Roughness"], vec![("NormalMap", -6)])), unnamed: 1, ..Material::default() };
    let (uasset, uexp) = unnamed.package();
    assert!(matches!(Package::new(Header::read(&uasset, &DEPARTING).expect("reads"), &uexp).find(Read::read), Err(Refused::Layout(_))));
    let (uasset, uexp) = Material { class: "Material", cached: Some((Vec::new(), vec![("NormalMap", -6)])), misstated: true, ..Material::default() }.package();
    assert_eq!(Package::new(Header::read(&uasset, &DEPARTING).expect("reads"), &uexp).find(Read::read), Err(Refused::Layout("a material's texture defaults")));
}

#[test]
fn a_material_of_unreal_5_binds_each_texture_parameters_default_by_the_path_it_lists_after_its_properties() {
    let (five, _, _) = scripts(&["/Script/Engine", "/Script/Engine/Material"]);
    let (scripts, mappings) = (Scripts::read(&five).expect("reads"), Mappings::read(&Master::mappings().bytes()).expect("reads"));
    let read = |master: &Master| {
        let bytes = master.bundle().bytes();
        let shared = Shared { scripts: Some(&scripts), imported: None };
        Package::new(Header::in_container(&bytes, shared, &Departures::STOCK).expect("reads").with_mappings(&mappings), &bytes).find(Read::read)
    };
    let felt = Reference::Imported { class: None, package: "/Game/Hats/T_Felt".into(), name: "T_Felt".into() };
    let parameter = |name: &str, texture| TextureParameter { name: name.into(), texture };
    let kinds = [(Engine::Five0, true, 1004), (Engine::Five0, false, 1004), (Engine::Five3, true, 1009), (Engine::Five4, false, 1012), (Engine::Five6, false, 1018)];
    for (engine, named, version) in kinds {
        let master = |textures, unnamed| Master { engine, named, scalars: vec!["Roughness"], textures, unnamed };
        let bound = Read { parent: None, textures: vec![parameter("BaseColor", Some(felt.clone())), parameter("NormalMap", None)], switches: vec![], master: true };
        let whole = master(vec![("BaseColor", true), ("NormalMap", false)], 0);
        assert_eq!(read(&whole), Ok(Some(bound.clone())), "{engine:?} {named}");
        let (uasset, uexp) = whole.bundle().filed(&Filed::of(version));
        assert_eq!(Package::new(Header::read(&uasset, &Departures::STOCK).expect("reads").with_mappings(&mappings), &uexp).find(Read::read), Ok(Some(bound)), "{engine:?} {named} in a pak");
        assert_eq!(read(&master(vec![], 0)), Ok(Some(Read { master: true, ..Read::default() })), "{engine:?} {named}");
        let mut none = whole.bundle();
        none.exports[0].data = [&none.exports[0].data[..whole.properties()], &[0; 8]].concat();
        assert_eq!(Package::new(Header::in_container(&none.bytes(), Shared { scripts: Some(&scripts), imported: None }, &Departures::STOCK).expect("reads").with_mappings(&mappings), &none.bytes()).find(Read::read), Ok(Some(Read { master: true, ..Read::default() })), "one that keeps nothing of them");
        assert_eq!(read(&master(vec![("BaseColor", true)], 1)), Err(Refused::Layout("a material's texture defaults, named otherwise than they are listed")), "{engine:?} {named}");
    }
}

#[test]
fn a_materials_parameters_of_nothing_but_zeros_are_none_and_a_list_of_them_that_does_not_read_is_refused() {
    let (five, _, _) = scripts(&["/Script/Engine", "/Script/Engine/Material"]);
    let mut usmap = Master::mappings();
    usmap.structs[0].3 = vec![(0, 1, "CachedExpressionData", Typed::Struct("Cached"))];
    usmap.structs.push(("Cached", None, 1, vec![(0, 1, "Parameters", Typed::Struct("MaterialCachedExpressionData"))]));
    let (scripts, mappings) = (Scripts::read(&five).expect("reads"), Mappings::read(&usmap.bytes()).expect("reads"));
    let master = |named| Master { engine: Engine::Five0, named, scalars: vec![], textures: vec![], unnamed: 0 }.bundle();
    let read = |bundle: Bundle| {
        let bytes = bundle.bytes();
        Package::new(Header::in_container(&bytes, Shared { scripts: Some(&scripts), imported: None }, &Departures::STOCK).expect("reads").with_mappings(&mappings), &bytes).find(Read::read)
    };
    for zeros in [nameless(&[(0, true)]), [nameless(&[(0, false)]), nameless(&[(0, true)])].concat()] {
        let mut bundle = master(false);
        bundle.exports[0].data = [zeros, vec![0; 8]].concat();
        assert_eq!(read(bundle), Ok(Some(Read { master: true, ..Read::default() })));
    }
    let mut bundle = master(true);
    let set = bundle.names.iter().position(|name| *name == "SetProperty").expect("a name") as u32 + 1;
    let data = &mut bundle.exports[0].data;
    let at = data.windows(8).rposition(|held| held == [set.to_le_bytes(), [0; 4]].concat()).expect("a set") + 8;
    data[at..at + 4].fill(0xff);
    assert_eq!(read(bundle), Err(Refused::Layout("a material's texture defaults")));
}
