// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use urtext_unreal_fixtures::{morph_target, morph_target_moving, morph_target_of, named, package, package_of, skeletal_mesh, skeletal_mesh_coloured, skeletal_mesh_listing, without_longer_sections, Export, FixtureLod, FixtureSection, Import};
use super::DEPARTING;
use super::held;
use crate::{MorphTarget, Moved, Refused, Section, SkeletalMesh, Skeleton};
use urtext_packages::{Departures, Header, Package, Payloads};

fn sections(slot: i16) -> Vec<FixtureSection> {
    vec![FixtureSection { slot: 0, first: 0, triangles: 2, base_vertex: 0, vertices: 3, bones: vec![0, 1] }, FixtureSection { slot, first: 6, triangles: 1, base_vertex: 3, vertices: 2, bones: vec![1] }]
}

fn read(lods: &[FixtureLod], departs: bool, morphs: &[&[i32]]) -> (Result<Option<SkeletalMesh>, Refused>, Vec<u8>, Vec<u8>) {
    let mut exports = vec![Export { class: -3, outer: 0, name: "SkeletalMesh", flags: 0, data: skeletal_mesh(lods, departs, 9, 5) }];
    exports.extend(morphs.iter().map(|sections| Export { class: -4, outer: 1, name: "MorphTarget", flags: 0, data: morph_target(sections) }));
    let (mut uasset, uexp) = package(&exports, exports.len(), 0, None);
    if !departs {
        without_longer_sections(&mut uasset);
    }
    let package = Package::new(Header::read(&uasset, &DEPARTING).expect("reads"), &uexp);
    (package.find(SkeletalMesh::read), uasset, uexp)
}

#[test]
fn a_mesh_gives_its_slots_skeleton_every_levels_sections_and_its_first_levels_buffers() {
    let lods = [FixtureLod { sections: sections(1), inline: true }, FixtureLod { sections: sections(0), inline: true }];
    let (mesh, _, uexp) = read(&lods, true, &[]);
    let mesh = mesh.expect("reads").expect("a mesh");
    let slots: Vec<(&str, Option<&str>)> = mesh.slots.iter().map(|s| (s.name.as_str(), s.material.as_deref())).collect();
    assert_eq!(slots, [("MI_Hair", Some("/Game/Body/MI_Hair")), ("MI_Face", None)]);
    let bones: Vec<(&str, Option<u16>, f32)> = mesh.bones.iter().map(|b| (b.name.as_str(), b.parent, b.pose.translation[2])).collect();
    assert_eq!(bones, [("Root", None, 0.0), ("Head", Some(0), 10.0), ("Tip", Some(1), 0.0)]);
    let section = |slot, first, count, base_vertex, vertices, bones: &[u16]| Section { slot, first, count, base_vertex, vertices, bones: bones.to_vec() };
    assert_eq!(mesh.lods[0].sections, [section(0, 0, 6, 0, 3, &[0, 1]), section(1, 6, 3, 3, 2, &[1])]);
    assert_eq!(mesh.lods[1].sections[1].slot, 0);
    let buffers = held(&mesh.lods[0], &Payloads { uexp: &uexp, ubulk: None, uptnl: None }).expect("reads").expect("inline");
    assert_eq!((buffers.index_size(), buffers.indices().len(), buffers.positions().len(), buffers.vertex_count()), (2, 18, 60, 5));
    assert_eq!((&buffers.positions()[12..16], &buffers.indices()[8..12]), (&1f32.to_le_bytes()[..], &[4, 0, 0, 0][..]));
    let first = &mesh.lods[0].sections;
    let moved = |section, vertex| buffers.influences(section, vertex).map(|i| (i.local, i.bone, i.share())).collect::<Vec<_>>();
    assert_eq!([moved(&first[0], 1), moved(&first[1], 4), moved(&first[1], 3)], [vec![(1, 1, 1.0)], vec![(0, 1, 1.0)], vec![]]);
}

#[test]
fn a_mesh_and_a_skeleton_of_an_engine_before_the_last_two_of_unreal_4_are_refused_by_its_version() {
    for class in ["SkeletalMesh", "Skeleton"] {
        let imports = [Import { class: "Package", outer: 0, name: "Engine" }, Import { class: "Class", outer: -1, name: class }];
        let (uasset, uexp) = package_of(&["None", "Package", "Class", "Engine", class], &imports, &[Export { class: -2, outer: 0, name: "Engine", flags: 0, data: vec![0; 40] }], 1, 518, None);
        let package = Package::new(Header::read(&uasset, &Departures::STOCK).expect("reads"), &uexp);
        let read = package.find(|object| if class == "Skeleton" { Ok(Skeleton::read(object)?.map(drop)) } else { Ok(SkeletalMesh::read(object)?.map(drop)) });
        assert_eq!(read, Err(Refused::Version(518)), "{class}");
    }
}

#[test]
fn a_skeletal_mesh_that_says_it_has_vertex_colours_gives_them_red_first() {
    let lods = [FixtureLod { sections: sections(1), inline: true }];
    let data = skeletal_mesh_coloured(&lods, &[0, 1, 2, 0, 1, 2, 3, 4, 3], &[[0.0; 3]; 5], &[[1, 2, 3, 4]; 5]);
    let (mut uasset, uexp) = package(&[Export { class: -3, outer: 0, name: "SkeletalMesh", flags: 0, data }], 1, 0, None);
    without_longer_sections(&mut uasset);
    let package = Package::new(Header::read(&uasset, &DEPARTING).expect("reads"), &uexp);
    let mesh = package.find(SkeletalMesh::read).expect("reads").expect("a mesh");
    let buffers = held(&mesh.lods[0], &Payloads { uexp: &uexp, ubulk: None, uptnl: None }).expect("reads").expect("inline");
    assert_eq!((buffers.colour(4), buffers.colour(5), buffers.colours().len()), (Some([3, 2, 1, 4]), None, 20));
}

#[test]
fn a_slots_and_a_bones_name_keep_the_number_stored_beside_them() {
    let mut data = skeletal_mesh(&[FixtureLod { sections: sections(1), inline: true }], true, 9, 5);
    for (written, number_at, number) in [([named("Tip"), 0, 1], 4, 13), ([u32::MAX, named("MI_Face"), 0], 8, 3)] {
        let written: Vec<u8> = written.iter().flat_map(|v| v.to_le_bytes()).collect();
        let at = data.windows(written.len()).position(|w| w == written).expect("the fixture names it");
        data[at + number_at] = number;
    }
    let (uasset, uexp) = package(&[Export { class: -3, outer: 0, name: "SkeletalMesh", flags: 0, data }], 1, 0, None);
    let package = Package::new(Header::read(&uasset, &DEPARTING).expect("reads"), &uexp);
    let mesh = package.find(SkeletalMesh::read).expect("reads").expect("a mesh");
    assert_eq!((mesh.slots[1].name.as_str(), mesh.bones[2].name.as_str()), ("MI_Face_2", "Tip_12"));
}

#[test]
fn a_level_of_no_buffers_at_the_end_of_its_object_reads() {
    let mut data = skeletal_mesh(&[FixtureLod { sections: sections(1), inline: true }], true, 9, 5);
    let buffers = (4..data.len() - 4).rfind(|&n| data[data.len() - n - 4..data.len() - n] == (n as u32).to_le_bytes()).expect("the last level's size");
    data.truncate(data.len() - buffers);
    let size = data.len() - 4;
    data[size..].fill(0);
    let (uasset, uexp) = package(&[Export { class: -3, outer: 0, name: "SkeletalMesh", flags: 0, data }], 1, 0, None);
    let package = Package::new(Header::read(&uasset, &DEPARTING).expect("reads"), &uexp);
    assert_eq!(package.find(SkeletalMesh::read).expect("reads").expect("a mesh").lods.len(), 1);
}

#[test]
fn a_section_is_longer_only_where_the_package_holds_the_name_that_says_so() {
    let lods = [FixtureLod { sections: sections(1), inline: true }];
    let (mesh, _, _) = read(&lods, false, &[]);
    assert_eq!(mesh.expect("reads").expect("a mesh").lods[0].sections[1].count, 3);
}

#[test]
fn morph_targets_count_against_the_sections_they_move_one_past_the_level_moving_none() {
    let lods = [FixtureLod { sections: sections(1), inline: true }];
    let (mesh, uasset, uexp) = read(&lods, true, &[&[0], &[0, 1], &[1, 2]]);
    let package = Package::new(Header::read(&uasset, &DEPARTING).expect("reads"), &uexp);
    assert_eq!(mesh.expect("reads").expect("a mesh").morphs(&package, None), Ok(crate::Morphs { moving: vec![2, 2], targets: vec![] }));
}

type Morphs = Result<(Vec<u32>, Vec<MorphTarget<'static>>), Refused>;

fn listing(mesh: Vec<u8>, near: Vec<u8>) -> (usize, Morphs) {
    let mesh = Export { class: -3, outer: 0, name: "SkeletalMesh", flags: 0, data: mesh };
    let near = Export { class: -4, outer: 1, name: "MorphTarget", flags: 0, data: near };
    let far = Export { class: -4, outer: 1, name: "MorphTarget_7", flags: 0, data: morph_target_of(&[]) };
    let (uasset, uexp) = package(&[mesh, near, far], 3, 0, None);
    let package = Package::new(Header::read(&uasset, &DEPARTING).expect("reads"), &uexp);
    let mesh = package.find(SkeletalMesh::read).expect("reads").expect("a mesh");
    let morphs = mesh.morphs(&package, None).map(|read| (read.moving, read.targets.into_iter().map(|target| MorphTarget { moved: None, ..target }).collect()));
    (mesh.lods[0].sections.len(), morphs)
}

#[test]
fn a_meshs_morph_targets_come_in_the_order_it_lists_them_each_with_its_name_and_what_it_moves_a_level() {
    let lods = [FixtureLod { sections: sections(1), inline: true }];
    let listed = |morphs: &[i32]| listing(skeletal_mesh_listing(morphs, &lods, true, 9, 5), morph_target_of(&[(3, &[0]), (1, &[1])])).1;
    let target = |name: &str, entries: &[u32], sections: &[i32]| MorphTarget { name: name.to_string(), entries: entries.to_vec(), sections: sections.to_vec(), moved: None };
    assert_eq!(listed(&[3, 2]), Ok((vec![1, 0], vec![target("MorphTarget_7", &[], &[]), target("MorphTarget", &[3, 1], &[0])])));
    assert_eq!([listed(&[2, 1]), listed(&[2, -4]), listed(&[2, 2])], [Ok((vec![1, 0], vec![])), Ok((vec![1, 0], vec![])), Ok((vec![1, 0], vec![]))]);
}

#[test]
fn a_walk_asked_to_keep_movement_holds_how_far_each_target_moves_each_vertex() {
    let lods = [FixtureLod { sections: sections(1), inline: true }];
    let (near, far) = ([(4, [0.5, -1.0, 2.0]), (1, [0.0, 0.25, -0.125])], [(2, [3.0, 0.0, 0.0])]);
    let mesh = Export { class: -3, outer: 0, name: "SkeletalMesh", flags: 0, data: skeletal_mesh_listing(&[2, 3], &lods, true, 9, 5) };
    let target = |name, moved: &[(u32, [f32; 3])], section| Export { class: -4, outer: 1, name, flags: 0, data: morph_target_moving(moved, &[section]) };
    let (uasset, uexp) = package(&[mesh, target("MorphTarget", &near, 0), target("MorphTarget_7", &far, 1)], 3, 0, None);
    let package = Package::new(Header::read(&uasset, &DEPARTING).expect("reads"), &uexp);
    let mesh = package.find(SkeletalMesh::read).expect("reads").expect("a mesh");
    let buffers = held(&mesh.lods[0], &Payloads { uexp: &uexp, ubulk: None, uptnl: None }).expect("reads").expect("buffers");
    let walked = |moved| mesh.morphs(&package, moved).expect("walks").targets.into_iter().map(|target| (target.entries, target.moved.map(|moved| moved.iter().collect()))).collect::<Vec<_>>();
    let kept = |held: &[(u32, [f32; 3])]| Some(held.iter().map(|&(vertex, by)| Moved { vertex, position: by, normal: [0.0; 3] }).collect::<Vec<_>>());
    assert_eq!(walked(Some(&buffers)), [(vec![2], kept(&near)), (vec![1], kept(&far))]);
    assert_eq!(walked(None), [(vec![2], None), (vec![1], None)]);
}

#[test]
fn a_package_whose_objects_lie_over_each_other_is_refused() {
    let mesh = Export { class: -3, outer: 0, name: "SkeletalMesh", flags: 0, data: skeletal_mesh(&[FixtureLod { sections: sections(1), inline: true }], true, 9, 5) };
    let from = mesh.data.len();
    let target = |name| Export { class: -4, outer: 1, name, flags: 0, data: morph_target_moving(&[(0, [0.0; 3]); 200], &[0]) };
    let (mut uasset, uexp) = package(&[mesh, target("MorphTarget"), target("MorphTarget_7")], 3, 0, None);
    let header = uasset.len();
    for row in [header - 2 * 104, header - 104] {
        uasset[row + 28..row + 36].copy_from_slice(&((uexp.len() - from) as u64).to_le_bytes());
        uasset[row + 36..row + 44].copy_from_slice(&((header + from) as u64).to_le_bytes());
    }
    assert_eq!(Header::read(&uasset, &DEPARTING).err(), Some(Refused::Malformed("the place of an object that overlaps another")));
}

#[test]
fn a_mesh_whose_morph_list_or_a_listed_targets_further_level_does_not_read_keeps_its_levels_and_counts_and_names_no_key() {
    let lods = [FixtureLod { sections: sections(1), inline: true }];
    let near = morph_target_of(&[(3, &[0]), (1, &[1])]);
    let mut broken = skeletal_mesh_listing(&[2], &lods, true, 9, 5);
    let listed: Vec<u8> = [named("ObjectProperty"), 0].iter().flat_map(|v| v.to_le_bytes()).collect();
    let at = broken.windows(listed.len()).position(|w| w == listed).expect("the fixture lists its morph targets");
    broken[at + listed.len() + 1] = 9;
    assert_eq!(listing(broken, near.clone()), (2, Ok((vec![1, 0], vec![]))));
    let cut = near[..near.len() - 8].to_vec();
    assert_eq!(listing(skeletal_mesh_listing(&[2], &lods, true, 9, 5), cut), (2, Ok((vec![1, 0], vec![]))));
}

#[test]
fn a_section_past_the_slots_the_skeleton_or_its_buffers_or_a_level_streamed_apart_is_refused() {
    let (mesh, _, _) = read(&[FixtureLod { sections: sections(2), inline: true }], true, &[]);
    assert_eq!(mesh, Err(Refused::Malformed("a section's slot")));
    let mut past = sections(1);
    past[1].bones = vec![3];
    let (mesh, _, _) = read(&[FixtureLod { sections: past, inline: true }], true, &[]);
    assert_eq!(mesh, Err(Refused::Malformed("a section's bone")));
    let (mesh, _, _) = read(&[FixtureLod { sections: sections(1), inline: false }], true, &[]);
    assert_eq!(mesh, Err(Refused::unsupported("a mesh level in a separate file")));
    let exports = [Export { class: -3, outer: 0, name: "SkeletalMesh", flags: 0, data: skeletal_mesh(&[FixtureLod { sections: sections(1), inline: true }], true, 9, 4) }];
    let (uasset, uexp) = package(&exports, 1, 0, None);
    let short = Package::new(Header::read(&uasset, &DEPARTING).expect("reads"), &uexp).find(SkeletalMesh::read).expect("reads").expect("a mesh");
    assert_eq!(held(&short.lods[0], &Payloads { uexp: &uexp, ubulk: None, uptnl: None }).err(), Some(Refused::Malformed("a level's buffers")));
}

#[test]
fn each_mesh_of_a_package_counts_the_morph_targets_that_lie_in_it_and_no_others() {
    let mesh = |name| Export { class: -3, outer: 0, name, flags: 0, data: skeletal_mesh(&[FixtureLod { sections: sections(1), inline: true }], true, 9, 5) };
    let target = |outer, name| Export { class: -4, outer, name, flags: 0, data: morph_target(&[0]) };
    let (uasset, uexp) = package(&[mesh("SkeletalMesh"), mesh("Root"), target(1, "MorphTarget"), target(2, "MorphTarget_7"), target(2, "MorphTarget_8")], 5, 0, None);
    let package = Package::new(Header::read(&uasset, &DEPARTING).expect("reads"), &uexp);
    let moving = package.objects().filter_map(|object| SkeletalMesh::read(object).expect("reads")).map(|mesh| mesh.morphs(&package, None).expect("reads").moving);
    assert_eq!(moving.collect::<Vec<_>>(), [vec![1, 0], vec![2, 0]]);
}
