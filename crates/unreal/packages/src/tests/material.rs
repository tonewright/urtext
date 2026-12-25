// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use urtext_unreal_fixtures::{Material, Named};
use super::DEPARTING;
use crate::{MaterialInstance, Package, Reference, Refused, TextureParameter};

fn read(material: Material) -> Option<MaterialInstance> {
    let (uasset, uexp) = material.package();
    let package = Package::read(&uasset, &DEPARTING).expect("reads");
    MaterialInstance::read(&package, &uexp).expect("its properties read")
}

fn instance() -> Material {
    Material { class: "MaterialInstanceConstant", ..Material::default() }
}

fn imported<'a>(class: &'a str, package: &'a str, name: &'a str) -> Option<Reference<'a>> {
    Some(Reference::Imported { class: Some(class.into()), package: package.into(), name: name.into() })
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
    assert_eq!(read.switches, [("BaseColor".to_string(), true), ("NormalMap".to_string(), false)]);
    assert_eq!(read.parent, None);
}

#[test]
fn a_reference_names_an_export_by_its_number_and_nothing_outside_the_maps() {
    let (uasset, _) = instance().package();
    let package = Package::read(&uasset, &DEPARTING).expect("reads");
    assert_eq!([1, 0, 2, -8].map(|index| package.reference(index)), [Some(Reference::Exported(0)), None, None, None]);
}

#[test]
fn texture_parameters_stated_as_anything_but_structs_are_refused() {
    let (uasset, uexp) = Material { textures: vec![("BaseColor", -4)], misstated: true, ..instance() }.package();
    let package = Package::read(&uasset, &DEPARTING).expect("reads");
    assert_eq!(MaterialInstance::read(&package, &uexp), Err(Refused::Layout("an array of structs")));
}

#[test]
fn a_package_exporting_neither_an_instance_nor_a_material_is_not_one() {
    let holds = |material: Material| {
        let (uasset, _) = material.package();
        MaterialInstance::in_package(&Package::read(&uasset, &DEPARTING).expect("reads"))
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
    assert_eq!(master(None), MaterialInstance { master: true, ..MaterialInstance::default() });
    let unnamed = Material { class: "Material", cached: Some((vec!["Roughness"], vec![("NormalMap", -6)])), unnamed: 1, ..Material::default() };
    let (uasset, uexp) = unnamed.package();
    assert!(matches!(MaterialInstance::read(&Package::read(&uasset, &DEPARTING).expect("reads"), &uexp), Err(Refused::Layout(_))));
    let (uasset, uexp) = Material { class: "Material", cached: Some((Vec::new(), vec![("NormalMap", -6)])), misstated: true, ..Material::default() }.package();
    assert_eq!(MaterialInstance::read(&Package::read(&uasset, &DEPARTING).expect("reads"), &uexp), Err(Refused::Layout("an array of objects")));
}
