// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use urtext_unreal_fixtures::{inline_maps, Material};
use super::DEPARTING;
use crate::{InlineMap, Material as Read, Refused};
use urtext_packages::{Departures, Header, Package};

fn read(maps: Vec<u8>, departures: &'static Departures) -> (Vec<u8>, Result<Vec<InlineMap>, Refused>) {
    let (uasset, uexp) = Material { class: "MaterialInstanceConstant", textures: vec![("BaseColor", -4)], maps, ..Material::default() }.package();
    let package = Package::new(Header::read(&uasset, departures).expect("reads"), &uexp);
    let instance = package.objects().find(|object| object.is_a(Read::CLASSES)).expect("an instance");
    (instance.data().expect("its data").to_vec(), InlineMap::read(instance).map(|maps| maps.expect("a material")))
}

#[test]
fn each_inline_map_names_its_textures_by_parameter_in_resource_order_and_lies_where_its_library_hash_does() {
    let (data, read) = read(inline_maps(&[([1; 20], 0, vec![Some("MainTex"), None, Some("Mask_2")]), ([2; 20], 3, vec![Some("Ramp")])]), &DEPARTING);
    let read = read.expect("reads");
    let named = |names: &[Option<&str>]| names.iter().map(|name| name.map(String::from)).collect::<Vec<_>>();
    assert_eq!(read.iter().map(|map| map.textures.clone()).collect::<Vec<_>>(), [named(&[Some("MainTex"), None, Some("Mask_2")]), named(&[Some("Ramp")])]);
    let hashed = |n: u8| data.windows(20).position(|window| window == [n; 20]).expect("held");
    assert!(read[0].at.contains(&hashed(1)) && read[1].at.contains(&hashed(2)) && read[0].at.end == read[1].at.start && read[1].at.end == data.len());
}

#[test]
fn a_material_keeping_no_maps_has_none_and_one_whose_maps_are_frozen_otherwise_is_refused() {
    assert_eq!(read(Vec::new(), &DEPARTING).1, Ok(Vec::new()));
    let maps = inline_maps(&[([1; 20], 0, vec![Some("MainTex")])]);
    assert_eq!(read(maps.clone(), &Departures::STOCK).1, Err(Refused::unsupported("a material's shader map, unless its layout is given in `Departures::frozen`,")));
    let mut twice = inline_maps(&[([1; 20], 0, vec![Some("MainTex")]), ([2; 20], 0, vec![Some("MainTex")])]);
    // The counts of the maps, of the names and of the places come in this order.
    let located = (0..twice.len() - 4).filter(|&at| twice[at..at + 4] == [2, 0, 0, 0]).nth(2).expect("the places are counted") + 4;
    twice.copy_within(located..located + 4, located + 6);
    assert_eq!(read(twice, &DEPARTING).1, Err(Refused::Malformed("the place of a shader map that overlaps another")));
    let mut miscounted = maps;
    miscounted[0] = 2;
    assert!(read(miscounted, &DEPARTING).1.is_err());
}

#[test]
fn a_texture_resource_is_its_inline_maps_entry_at_half_its_place_and_a_samplers_is_none() {
    assert_eq!([0, 14, 15].map(crate::texture_parameter_of), [Some(0), Some(7), None]);
}
