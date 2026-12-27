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

fn set(name: &str, texture: Option<Reference<'static>>) -> TextureParameter {
    TextureParameter { name: name.into(), texture, default: false }
}

fn default(name: &str, texture: Option<Reference<'static>>) -> TextureParameter {
    TextureParameter { default: true, ..set(name, texture) }
}

#[test]
fn an_instance_names_its_parent_and_each_texture_by_its_parameter_through_the_packages_they_lie_in_numbers_kept() {
    for (class, named) in [("MaterialInstanceConstant", Named::Info), ("MaterialInstanceConstant", Named::Bare), ("LandscapeMaterialInstanceConstant", Named::Info)] {
        let read = read(Material { class, parent: -2, textures: vec![("BaseColor", -4), ("NormalMap", -6), ("BaseColor", 0)], named, ..Material::default() }).expect("an instance");
        assert_eq!((read.parent, read.master), (imported("MaterialInstanceConstant", "/Game/Body/MI_Base", "MI_Base"), false));
        assert_eq!(read.textures, [
            set("BaseColor", imported("Texture2D", "/Game/Body/T_Hair_D", "T_Hair_D")),
            set("NormalMap", imported("Texture2D", "/Game/Body/T_Hair_N_1", "T_Hair_N_1")),
            set("BaseColor", None),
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
fn how_a_material_is_blended_is_its_overrides_word_where_they_are_in_force_and_else_its_own() {
    let blend = |class, blend, overrides| read(Material { class, blend, overrides, ..Material::default() }).expect("a material").blend;
    let instance = "MaterialInstanceConstant";
    assert_eq!(blend("Material", Some("EBlendMode::BLEND_Masked"), None).as_deref(), Some("BLEND_Masked"));
    assert_eq!(blend(instance, Some("BLEND_Masked"), Some((Some("BLEND_Translucent"), true))).as_deref(), Some("BLEND_Translucent"));
    assert_eq!(blend(instance, Some("BLEND_Masked"), Some((Some("BLEND_Translucent"), false))).as_deref(), Some("BLEND_Masked"));
    assert_eq!(blend(instance, Some("BLEND_Masked"), Some((None, true))).as_deref(), Some("BLEND_Opaque"), "the default, left out");
    assert_eq!([blend(instance, None, Some((Some("BLEND_Masked"), false))), blend("Material", None, None)], [None, None]);
}

#[test]
fn a_blend_mode_that_does_not_read_costs_the_material_nothing_else() {
    let made = |mode| Material { textures: vec![("BaseColor", -4)], blend: Some(mode), ..instance() }.package();
    let ((uasset, mut uexp), (_, other)) = (made("BLEND_Masked"), made("BLEND_Translucent"));
    let at = uexp.iter().zip(&other).position(|(a, b)| a != b).expect("the mode");
    uexp[at] = 0xff;
    let package = Package::new(Header::read(&uasset, &DEPARTING).expect("reads"), &uexp);
    let read = package.find(Read::read).expect("reads").expect("an instance");
    assert_eq!((read.textures.len(), read.blend), (1, None));
}

#[test]
fn an_instance_takes_from_its_parents_what_it_does_not_set_itself() {
    let (hair, other) = (imported("Texture2D", "/Game/Body/T_Hair_D", "T_Hair_D"), imported("Texture2D", "/Game/Body/T_Hair_N_1", "T_Hair_N_1"));
    let mut material = read(Material { parent: -2, textures: vec![("BaseColor", -4), ("NormalMap", 0)], switches: vec![("BaseColor", false, true)], ..instance() }).expect("an instance");
    let parent = read(Material { parent: -6, textures: vec![("basecolor", -6), ("Roughness", -4), ("Roughness", -6)], switches: vec![("basecolor", true, true), ("NormalMap", true, true)], blend: Some("BLEND_Masked"), ..instance() });
    let master = read(Material { class: "Material", blend: Some("BLEND_Translucent"), cached: Some((Vec::new(), vec![("Roughness", -6), ("NormalMap", -6)])), ..Material::default() });
    let mut parents = [parent, master].into_iter();
    material.inherit(|_| parents.next().flatten());
    assert_eq!(material.textures, [set("BaseColor", hair.clone()), default("NormalMap", other.clone()), set("Roughness", hair), set("Roughness", other)]);
    assert_eq!(material.switches, [Switch { name: "BaseColor".into(), on: false }, Switch { name: "NormalMap".into(), on: true }]);
    assert_eq!((material.blend.as_deref(), material.parent.is_some(), material.master), (Some("BLEND_Masked"), true, false));
}

#[test]
fn a_parent_is_followed_out_of_the_package_and_never_in_a_circle() {
    let held = |parent| Read { parent, textures: vec![set("BaseColor", Some(Reference::Exported(3)))], ..Read::default() };
    let abroad = Reference::Imported { class: None, package: "/Game/Body/MI_Hair".into(), name: "MI_Hair".into() };
    for (first, bound, wanted) in [(Reference::Exported(1), Reference::Exported(3), 1), (abroad, Reference::Unlinked, 2)] {
        let (mut material, mut asked) = (Read { parent: Some(first), ..Read::default() }, 0);
        material.inherit(|_| {
            asked += 1;
            Some(held(Some(Reference::Exported(1))))
        });
        assert_eq!((material.textures, asked), (vec![set("BaseColor", Some(bound))], wanted));
    }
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
    assert_eq!(package.find(Read::read), Err(Refused::Malformed("an array of structs")));
}

#[test]
fn a_package_exporting_neither_an_instance_nor_a_material_is_not_one() {
    let holds = |material: Material| {
        let (uasset, _) = material.package();
        Header::read(&uasset, &DEPARTING).expect("reads").exported(Read::CLASSES).is_some()
    };
    assert_eq!(["MaterialInstanceConstant", "Material", "Texture2D"].map(|class| holds(Material { class, ..Material::default() })), [true, true, false]);
    assert_eq!(read(Material { class: "Texture2D", parent: -2, ..Material::default() }), None);
}

#[test]
fn a_material_overrides_nothing_binds_each_texture_parameters_default_by_its_third_entry_and_is_refused_where_they_differ_in_number() {
    let master = |cached| read(Material { class: "Material", parent: -2, textures: vec![("BaseColor", -4)], cached, ..Material::default() }).expect("a material");
    let read = master(Some((vec!["Roughness"], vec![("BaseColor", -4), ("NormalMap", 0)])));
    assert_eq!((read.parent, read.master), (None, true));
    assert_eq!(read.textures, [default("BaseColor", imported("Texture2D", "/Game/Body/T_Hair_D", "T_Hair_D")), default("NormalMap", None)]);
    assert_eq!(master(Some((vec!["Roughness"], vec![("NormalMap", -6)]))).textures, [default("NormalMap", imported("Texture2D", "/Game/Body/T_Hair_N_1", "T_Hair_N_1"))]);
    assert_eq!(master(None), Read { master: true, ..Read::default() });
    let unnamed = Material { class: "Material", cached: Some((vec!["Roughness"], vec![("NormalMap", -6)])), unnamed: 1, ..Material::default() };
    let (uasset, uexp) = unnamed.package();
    assert_eq!(Package::new(Header::read(&uasset, &DEPARTING).expect("reads"), &uexp).find(Read::read), Err(Refused::Malformed("the count of a material's texture defaults")));
    let (uasset, uexp) = Material { class: "Material", cached: Some((Vec::new(), vec![("NormalMap", -6)])), misstated: true, ..Material::default() }.package();
    assert_eq!(Package::new(Header::read(&uasset, &DEPARTING).expect("reads"), &uexp).find(Read::read), Err(Refused::Malformed("a material's texture defaults")));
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
    let kinds = [(Engine::Five0, true, 1004), (Engine::Five0, false, 1004), (Engine::Five3, true, 1009), (Engine::Five4, false, 1012), (Engine::Five6, false, 1018)];
    for (engine, named, version) in kinds {
        let master = |textures, unnamed| Master { engine, named, scalars: vec!["Roughness"], textures, unnamed };
        let bound = Read { textures: vec![default("BaseColor", Some(felt.clone())), default("NormalMap", None)], master: true, ..Read::default() };
        let whole = master(vec![("BaseColor", true), ("NormalMap", false)], 0);
        assert_eq!(read(&whole), Ok(Some(bound.clone())), "{engine:?} {named}");
        let (uasset, uexp) = whole.bundle().filed(&Filed::of(version));
        assert_eq!(Package::new(Header::read(&uasset, &Departures::STOCK).expect("reads").with_mappings(&mappings), &uexp).find(Read::read), Ok(Some(bound)), "{engine:?} {named} in a pak");
        assert_eq!(read(&master(vec![], 0)), Ok(Some(Read { master: true, ..Read::default() })), "{engine:?} {named}");
        let mut none = whole.bundle();
        none.exports[0].data = [&none.exports[0].data[..whole.properties()], &[0; 8]].concat();
        assert_eq!(Package::new(Header::in_container(&none.bytes(), Shared { scripts: Some(&scripts), imported: None }, &Departures::STOCK).expect("reads").with_mappings(&mappings), &none.bytes()).find(Read::read), Ok(Some(Read { master: true, ..Read::default() })), "one that keeps nothing of them");
        assert_eq!(read(&master(vec![("BaseColor", true)], 1)), Err(Refused::Malformed("the count of a material's texture defaults")), "{engine:?} {named}");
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
    assert_eq!(read(bundle), Err(Refused::Malformed("a material's texture defaults")));
}
