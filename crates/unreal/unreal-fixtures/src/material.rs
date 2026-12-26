// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::package::{numbered, package_of, Export, Import};
use crate::W;

const NAMES: [&str; 54] = [
    "None", "MaterialInstanceConstant", "Package", "Texture2D", "Material", "/Game/Body/MI_Base", "MI_Base", "/Game/Body/T_Hair_D", "T_Hair_D",
    "/Game/Body/T_Hair_N", "T_Hair_N", "MI_Hair", "Parent", "ObjectProperty", "TextureParameterValues", "ArrayProperty", "StructProperty",
    "TextureParameterValue", "ParameterInfo", "MaterialParameterInfo", "Name", "NameProperty", "Association", "ByteProperty",
    "EMaterialParameterAssociation", "ParameterValue", "ExpressionGUID", "Guid", "ParameterName", "BaseColor", "NormalMap", "basecolor",
    "StaticParameters", "StaticParameterSet", "StaticSwitchParameters", "StaticSwitchParameter", "Value", "BoolProperty", "bOverride",
    "MapProperty", "IntProperty", "Unread", "CachedExpressionData", "MaterialCachedExpressionData", "Parameters",
    "MaterialCachedParameters", "RuntimeEntries", "MaterialCachedParameterEntry", "ParameterInfos", "ScalarValues", "FloatProperty",
    "TextureValues", "Roughness", "LandscapeMaterialInstanceConstant",
];

/// What a fixture material instance's parameters are named by: the engine's `ParameterInfo`, or an older `ParameterName`.
#[derive(Clone, Copy, Default)]
pub enum Named {
    /// A `ParameterInfo` struct holding its name and its association, an expression's GUID after it.
    #[default]
    Info,
    /// A bare `ParameterName`.
    Bare,
}

/// A fixture material instance package, `MI_Hair`. Its imports are the parent instance `MI_Base` (index -2) and the
/// textures `T_Hair_D` (-4) and `T_Hair_N_1` (-6, its name numbered), each after the package it lies in; its class is
/// the import of `class`.
#[derive(Clone, Default)]
pub struct Material {
    /// Its class's name, one of the package's names.
    pub class: &'static str,
    /// The import it overrides, zero for none.
    pub parent: i32,
    /// Each texture parameter it sets: a parameter name and an import's index, zero for none.
    pub textures: Vec<(&'static str, i32)>,
    /// How its parameters are named.
    pub named: Named,
    /// Each static switch it lists: a name, its value and whether it overrides the parent's.
    pub switches: Vec<(&'static str, bool, bool)>,
    /// Whether its texture parameters, or a master's defaults, are stated as an array of integers rather than of
    /// structs or objects.
    pub misstated: bool,
    /// Bytes after its properties, where a cooked material keeps its shader maps.
    pub maps: Vec<u8>,
    /// A master's cached parameters, where it states them: each scalar parameter's name, then each texture
    /// parameter's name and its default, an import's index, zero for none.
    pub cached: Option<Cached>,
    /// Defaults its cached parameters hold past the textures they name, none of them set.
    pub unnamed: usize,
}

/// A master's cached parameters: each scalar parameter's name, then each texture parameter's name and its default.
pub type Cached = (Vec<&'static str>, Vec<(&'static str, i32)>);

impl Material {
    /// Its `.uasset` and `.uexp`.
    pub fn package(&self) -> (Vec<u8>, Vec<u8>) {
        let mut imports = vec![
            Import { class: "Package", outer: 0, name: "/Game/Body/MI_Base" },
            Import { class: "MaterialInstanceConstant", outer: -1, name: "MI_Base" },
            Import { class: "Package", outer: 0, name: "/Game/Body/T_Hair_D" },
            Import { class: "Texture2D", outer: -3, name: "T_Hair_D" },
            Import { class: "Package", outer: 0, name: "/Game/Body/T_Hair_N_1" },
            Import { class: "Texture2D", outer: -5, name: "T_Hair_N_1" },
        ];
        imports.push(Import { class: "None", outer: 0, name: self.class });
        let mut w = W::default();
        n(&mut w, "Unread");
        n(&mut w, "MapProperty");
        w.i32(4).i32(0);
        n(&mut w, "IntProperty");
        n(&mut w, "IntProperty");
        w.u8(1).zeros(16).i32(0);
        if self.parent != 0 {
            tag(&mut w, "Parent", "ObjectProperty", 4, |w| {
                w.i32(self.parent);
            });
        }
        if !self.switches.is_empty() {
            let mut elements = W::default();
            for (name, value, set) in &self.switches {
                info(&mut elements, name);
                boolean(&mut elements, "Value", *value);
                boolean(&mut elements, "bOverride", *set);
                n(&mut elements, "None");
            }
            let mut set = W::default();
            array(&mut set, "StaticSwitchParameters", "StaticSwitchParameter", self.switches.len(), &elements.0, false);
            n(&mut set, "None");
            structure(&mut w, "StaticParameters", "StaticParameterSet", &set.0);
        }
        let mut elements = W::default();
        for (name, texture) in &self.textures {
            match self.named {
                Named::Info => info(&mut elements, name),
                Named::Bare => tag(&mut elements, "ParameterName", "NameProperty", 8, |w| n(w, name)),
            }
            tag(&mut elements, "ParameterValue", "ObjectProperty", 4, |w| {
                w.i32(*texture);
            });
            structure(&mut elements, "ExpressionGUID", "Guid", &[3; 16]);
            n(&mut elements, "None");
        }
        array(&mut w, "TextureParameterValues", "TextureParameterValue", self.textures.len(), &elements.0, self.misstated);
        if let Some((scalars, textures)) = &self.cached {
            cached(&mut w, scalars, textures, self.unnamed, self.misstated);
        }
        n(&mut w, "None");
        w.i32(0);
        w.0.extend(&self.maps);
        let class = -(imports.len() as i32);
        package_of(&NAMES, &imports, &[Export { class, outer: 0, name: "MI_Hair", flags: 0, data: w.0 }], 1, 522, None)
    }
}

/// A shader map [`inline_maps`] freezes: its library hash, its quality and the parameter naming each texture.
pub type FrozenMap<'a> = ([u8; 20], u8, Vec<Option<&'a str>>);

/// The bytes a cooked material keeps its shader maps inline in, for [`Material::maps`]: each map's library hash, at the
/// end of its resource, its quality and the parameter naming each texture its uniform buffer binds, none for a texture
/// no parameter names, a name ending `_<n>` frozen as its stem numbered `n + 1`.
pub fn inline_maps(maps: &[FrozenMap<'_>]) -> Vec<u8> {
    let numbered = |name: &str| -> (String, u32) {
        match name.rsplit_once('_').and_then(|(stem, n)| Some((stem, n.parse::<u32>().ok()?))) {
            Some((stem, n)) => (stem.to_string(), n + 1),
            None => (name.to_string(), 0),
        }
    };
    let mut names: Vec<String> = vec![String::from("None")];
    for (stem, _) in maps.iter().flat_map(|(_, _, textures)| textures.iter().flatten()).map(|name| numbered(name)) {
        if !names.contains(&stem) {
            names.push(stem);
        }
    }
    let mut resources: Vec<Vec<u8>> = Vec::new();
    for (hash, quality, textures) in maps {
        let first = 0xb0 + 16 * 6;
        let mut content = W::default();
        content.zeros(0xb0).u64((((first - 0xb0) as u64) << 1) | 1).i32(textures.len() as i32).i32(textures.len() as i32).zeros(80);
        let mut scripts = W::default();
        for (k, name) in textures.iter().enumerate() {
            content.zeros(12).i32(-1).u8(2).zeros(7).i32(k as i32).u8(0).u8(0xff).zeros(2);
            if let Some(name) = name {
                let (stem, number) = numbered(name);
                let index = names.iter().position(|held| *held == stem).expect("listed");
                scripts.u32(index as u32).u32(number).u32(1).u32((first + 32 * k) as u32);
            }
        }
        let mut resource = W::default();
        resource.u32(1).u32(u32::from(*quality)).u32(4).zeros(20);
        resource.u32(8).u32(0x29).u32(content.0.len() as u32);
        resource.0.extend(&content.0);
        resource.u32(0).u32(textures.iter().flatten().count() as u32).u32(0);
        resource.0.extend(&scripts.0);
        resource.0.extend(hash);
        resource.zeros(4);
        resources.push(resource.0);
    }
    let mut w = W::default();
    w.i32(maps.len() as i32).i32(names.len() as i32);
    for name in &names {
        w.fstring(name).u32(0);
    }
    w.i32(maps.len() as i32);
    let mut offset = 0;
    for ((_, quality, _), resource) in maps.iter().zip(&resources) {
        w.u32(offset).u8(4).u8(*quality);
        offset += resource.len() as u32;
    }
    w.zeros(8);
    resources.iter().for_each(|resource| w.0.extend(resource));
    w.0
}

fn n(w: &mut W, name: &str) {
    numbered(w, &NAMES, name);
}

fn tag(w: &mut W, name: &str, kind: &str, size: i32, value: impl FnOnce(&mut W)) {
    n(w, name);
    n(w, kind);
    w.i32(size).i32(0);
    if kind == "ByteProperty" {
        n(w, "EMaterialParameterAssociation");
    }
    w.u8(0);
    value(w);
}

fn boolean(w: &mut W, name: &str, value: bool) {
    n(w, name);
    n(w, "BoolProperty");
    w.i32(0).i32(0).u8(value as u8).u8(0);
}

fn structure(w: &mut W, name: &str, inner: &str, value: &[u8]) {
    n(w, name);
    n(w, "StructProperty");
    w.i32(value.len() as i32).i32(0);
    n(w, inner);
    w.zeros(16).u8(1).zeros(16);
    w.0.extend(value);
}

fn cached(w: &mut W, scalars: &[&str], textures: &[(&str, i32)], unnamed: usize, misstated: bool) {
    let mut parameters = W::default();
    let names: [Vec<&str>; 3] = [scalars.to_vec(), Vec::new(), textures.iter().map(|(name, _)| *name).collect()];
    // The engine leaves out one that is empty.
    for (at, names) in names.iter().enumerate().filter(|(_, names)| !names.is_empty()) {
        let mut infos = W::default();
        for name in names {
            info_fields(&mut infos, name);
        }
        let mut entry = W::default();
        array(&mut entry, "ParameterInfos", "MaterialParameterInfo", names.len(), &infos.0, false);
        n(&mut entry, "None");
        n(&mut parameters, "RuntimeEntries");
        n(&mut parameters, "StructProperty");
        parameters.i32(entry.0.len() as i32).i32(at as i32);
        n(&mut parameters, "MaterialCachedParameterEntry");
        parameters.zeros(16).u8(0);
        parameters.0.extend(&entry.0);
    }
    listed(&mut parameters, "ScalarValues", "FloatProperty", scalars.len(), |w| scalars.iter().for_each(|_| _ = w.f32(0.5)));
    listed(&mut parameters, "TextureValues", if misstated { "IntProperty" } else { "ObjectProperty" }, textures.len() + unnamed, |w| textures.iter().map(|(_, texture)| *texture).chain(std::iter::repeat_n(0, unnamed)).for_each(|texture| _ = w.i32(texture)));
    n(&mut parameters, "None");
    let mut data = W::default();
    structure(&mut data, "Parameters", "MaterialCachedParameters", &parameters.0);
    n(&mut data, "None");
    structure(w, "CachedExpressionData", "MaterialCachedExpressionData", &data.0);
}

fn listed(w: &mut W, name: &str, inner: &str, count: usize, elements: impl FnOnce(&mut W)) {
    let mut value = W::default();
    value.i32(count as i32);
    elements(&mut value);
    n(w, name);
    n(w, "ArrayProperty");
    w.i32(value.0.len() as i32).i32(0);
    n(w, inner);
    w.u8(0);
    w.0.extend(&value.0);
}

fn info_fields(w: &mut W, name: &str) {
    tag(w, "Name", "NameProperty", 8, |w| n(w, name));
    tag(w, "Association", "ByteProperty", 8, |w| n(w, "None"));
    n(w, "None");
}

fn info(w: &mut W, name: &str) {
    let mut info = W::default();
    info_fields(&mut info, name);
    structure(w, "ParameterInfo", "MaterialParameterInfo", &info.0);
}

fn array(w: &mut W, name: &str, inner: &str, count: usize, elements: &[u8], misstated: bool) {
    let mut value = W::default();
    value.i32(count as i32);
    n(&mut value, name);
    n(&mut value, "StructProperty");
    value.i32(elements.len() as i32).i32(0);
    n(&mut value, inner);
    value.zeros(16).u8(0);
    value.0.extend(elements);
    n(w, name);
    n(w, "ArrayProperty");
    w.i32(value.0.len() as i32).i32(0);
    n(w, if misstated { "IntProperty" } else { "StructProperty" });
    w.u8(0);
    w.0.extend(&value.0);
}

#[cfg(test)]
mod tests {
    use super::*;
    use urtext_packages::{Departures, Header, Material as Read, Package, Refused};

    #[test]
    fn the_bytes_after_its_properties_are_in_the_package_and_a_material_without_any_has_none() {
        let find = |material: &Material| {
            let (_, body) = material.package();
            body.windows(4).any(|window| window == [0xa1, 0xb2, 0xc3, 0xd4])
        };
        assert!(find(&Material { class: "MaterialInstanceConstant", maps: vec![0xa1, 0xb2, 0xc3, 0xd4], ..Material::default() }));
        assert!(!find(&Material { class: "MaterialInstanceConstant", ..Material::default() }));
    }

    #[test]
    fn a_masters_cached_textures_and_an_instances_parameters_read_back_by_name_and_a_default_past_the_names_is_refused() {
        let read = |material: Material| {
            let (uasset, uexp) = material.package();
            Package::new(Header::read(&uasset, &Departures::STOCK).expect("reads"), &uexp).find(Read::read)
        };
        let names = |material: Material| read(material).expect("read").expect("a material").textures.into_iter().map(|parameter| parameter.name).collect::<Vec<_>>();
        let master = Material { class: "Material", cached: Some((vec!["Roughness"], vec![("BaseColor", -4)])), ..Material::default() };
        assert_eq!(names(master.clone()), ["BaseColor"]);
        assert_eq!(names(Material { class: "MaterialInstanceConstant", textures: vec![("NormalMap", -6)], ..Material::default() }), ["NormalMap"]);
        let refused = |material: Material| read(material).err();
        let layout = Refused::Layout;
        assert_eq!([refused(Material { unnamed: 1, ..master.clone() }), refused(Material { misstated: true, ..master })], [Some(layout("a material's texture defaults, named otherwise than they are listed")), Some(layout("a material's texture defaults"))]);
    }
}
