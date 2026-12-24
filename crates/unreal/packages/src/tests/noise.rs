// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::DEPARTING;
use crate::{inline_maps, texture_binds, Departures, properties, rows, MaterialInstance, Package, Payloads, ShaderLibrary, SkeletalMesh, Texture, Unprep};
use urtext_unreal_fixtures::{data_table, header_len, library, morph_target, package, skeletal_mesh_listing, texture, Bulk, Export, FixtureLod, FixtureSection, FrozenMap, Material};

struct Noise(u64);

impl Noise {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }

    fn spoil(&mut self, bytes: &mut Vec<u8>) {
        for _ in 0..=self.below(3) {
            let (at, value) = (self.below(bytes.len()), [0, 1, 0x7f, 0x80, 0xff, self.below(256) as u8][self.below(6)]);
            let run = [1, 1, 4, 8][self.below(4)].min(bytes.len() - at);
            bytes[at..at + run].fill(value);
        }
        if self.below(8) == 0 {
            bytes.truncate(self.below(bytes.len()) + 1);
        }
    }
}

fn samples() -> Vec<(Vec<u8>, Vec<u8>)> {
    let section = FixtureSection { slot: 0, first: 0, triangles: 2, base_vertex: 0, vertices: 3, bones: vec![0, 1] };
    let mesh = skeletal_mesh_listing(&[2], &[FixtureLod { sections: vec![section], inline: true }], true, 6, 3);
    let mesh = [Export { class: -3, outer: 0, name: "SkeletalMesh", flags: 0, data: mesh }, Export { class: -4, outer: 1, name: "MorphTarget", flags: 0, data: morph_target(&[0]) }];
    let levels = texture(true, Some(true), &[(64, Bulk::Inline(vec![9; 40])), (32, Bulk::AtEnd(8))], false, header_len(1));
    let map: FrozenMap = ([1; 20], 0, vec![Some("MainTex"), None]);
    let instance = Material { class: "MaterialInstanceConstant", parent: -2, textures: vec![("BaseColor", -4)], switches: vec![("NormalMap", true, true)], maps: urtext_unreal_fixtures::inline_maps(&[map]), ..Material::default() };
    let master = Material { class: "Material", cached: Some((vec!["Roughness"], vec![("BaseColor", -4)])), ..Material::default() };
    vec![package(&mesh, 2, 0, None), package(&[Export { class: -1, outer: 0, name: "T_Skin", flags: 0, data: levels }], 1, 0, None), instance.package(), master.package(), data_table("Hat", &[("101", "/Game/A.A")])]
}

fn read_all(uasset: &[u8], uexp: &[u8], departures: &Departures) {
    let Ok(package) = Package::read(uasset, departures) else { return };
    let payloads = Payloads { uexp, ubulk: Some(uexp), uptnl: None };
    if let Ok(Some(texture)) = Texture::read(&package, uexp) {
        let mut unprep = Unprep::default();
        (0..texture.levels.len()).for_each(|n| _ = texture.level(n, &payloads, &mut unprep));
    }
    if let Ok(Some(mesh)) = SkeletalMesh::read(&package, uexp) {
        _ = mesh.morphs(&package, uexp, true);
        for lod in &mesh.lods {
            let Ok(Some(buffers)) = lod.buffers(&payloads) else { continue };
            lod.sections.iter().for_each(|section| _ = buffers.influences(section, section.base_vertex).count());
        }
    }
    _ = MaterialInstance::read(&package, uexp);
    for (n, export) in package.exports().iter().enumerate() {
        _ = (package.class(export), package.outer(export), package.reference(n as i32 + 1), package.reference(-(n as i32) - 1));
        _ = (properties(&package, export, uexp), rows(&package, export, uexp));
        if let Ok(data) = package.data(export, uexp) {
            _ = inline_maps(&package, data);
        }
    }
}

#[test]
fn a_spoilt_package_or_library_is_read_or_refused_and_never_panics() {
    let mut noise = Noise(0x9e37_79b9_7f4a_7c15);
    for (uasset, uexp) in samples() {
        for _ in 0..6_000 {
            let (mut head, mut body) = (uasset.clone(), uexp.clone());
            noise.spoil(if noise.0 & 0x100 == 0 { &mut head } else { &mut body });
            read_all(&head, &body, if noise.0 & 0x200 == 0 { &DEPARTING } else { &Departures::STOCK });
        }
    }
    let good = library(&[([1; 20], vec![0, 1]), ([2; 20], vec![1])], &[(vec![3; 60], 5), (vec![4; 90], 0)]);
    for _ in 0..6_000 {
        let mut bytes = good.clone();
        noise.spoil(&mut bytes);
        if let Ok(library) = ShaderLibrary::read(&mut &bytes[..]) {
            _ = (library.maps_in(&bytes), library.fetch(&mut &bytes[..], &[0, 1], &mut |_, _| ()));
            (0..library.maps()).for_each(|map| library.shaders(map).iter().for_each(|&shader| _ = library.stage(shader)));
        }
    }
    let (table, tail) = (super::shader_code::head(&[0, 1, 0x0100_0000, u32::MAX]), super::shader_code::tail(&["View", "Material"]));
    for _ in 0..6_000 {
        let (mut head, mut names) = (table.clone(), tail.clone());
        noise.spoil(if noise.0 & 0x100 == 0 { &mut head } else { &mut names });
        _ = texture_binds(&head, &names);
    }
}
