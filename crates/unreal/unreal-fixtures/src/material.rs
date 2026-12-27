// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::package::{parted, package_of, Export, Import};
use crate::{Tagged, W};

const NAMES: [&str; 62] = [
    "None", "MaterialInstanceConstant", "Package", "Texture2D", "Material", "/Game/Body/MI_Base", "MI_Base", "/Game/Body/T_Hair_D", "T_Hair_D",
    "/Game/Body/T_Hair_N", "T_Hair_N", "MI_Hair", "Parent", "ObjectProperty", "TextureParameterValues", "ArrayProperty", "StructProperty",
    "TextureParameterValue", "ParameterInfo", "MaterialParameterInfo", "Name", "NameProperty", "Association", "ByteProperty",
    "EMaterialParameterAssociation", "ParameterValue", "ExpressionGUID", "Guid", "ParameterName", "BaseColor", "NormalMap", "basecolor",
    "StaticParameters", "StaticParameterSet", "StaticSwitchParameters", "StaticSwitchParameter", "Value", "BoolProperty", "bOverride",
    "MapProperty", "IntProperty", "Unread", "CachedExpressionData", "MaterialCachedExpressionData", "Parameters",
    "MaterialCachedParameters", "RuntimeEntries", "MaterialCachedParameterEntry", "ParameterInfos", "ScalarValues", "FloatProperty",
    "TextureValues", "Roughness", "LandscapeMaterialInstanceConstant", "BlendMode", "EBlendMode", "EBlendMode::BLEND_Masked", "BLEND_Masked",
    "bOverride_BlendMode", "BLEND_Translucent", "BasePropertyOverrides", "MaterialInstanceBasePropertyOverrides",
];

const TAGS: Tagged = Tagged(&NAMES);

/// How a material instance names its parameters.
#[derive(Clone, Copy, Default)]
pub enum Named {
    /// By a `ParameterInfo` struct with the name and the association.
    #[default]
    Info,
    /// By a bare `ParameterName`, as older engines do.
    Bare,
}

/// The package of the material instance `MI_Hair`. It imports the instance `MI_Base` (reference -2) and the textures
/// `T_Hair_D` (-4) and `T_Hair_N_1` (-6), each after its package.
#[derive(Clone, Default)]
pub struct Material {
    /// The name of its class, one of the package's names.
    pub class: &'static str,
    /// The reference to its parent, or zero for none.
    pub parent: i32,
    /// The texture parameters: the name and the reference to the texture, or zero for none.
    pub textures: Vec<(&'static str, i32)>,
    /// How it names its texture parameters.
    pub named: Named,
    /// The static switches: the name, the value, and whether it overrides the parent's.
    pub switches: Vec<(&'static str, bool, bool)>,
    /// How it is blended (`BLEND_Masked`), if it states that itself.
    pub blend: Option<&'static str>,
    /// How it is blended by its overrides, if they state it, and whether they are in force.
    pub overrides: Option<(Option<&'static str>, bool)>,
    /// Whether the texture parameters, or a master's texture defaults, are written with a wrong element type,
    /// `IntProperty`.
    pub misstated: bool,
    /// The bytes after its properties, where a cooked material keeps its shader maps. See [`inline_maps`].
    pub maps: Vec<u8>,
    /// The cached parameters of a master material, if it states them.
    pub cached: Option<Cached>,
    /// The number of further, empty texture defaults in its cached parameters.
    pub unnamed: usize,
}

/// A master material's cached parameters: the scalars' names, then each texture's name and default, a reference or
/// zero.
pub type Cached = (Vec<&'static str>, Vec<(&'static str, i32)>);

impl Material {
    /// Returns the `.uasset` and the `.uexp`.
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
            TAGS.head(&mut w, "Parent", "ObjectProperty", 4, None);
            w.i32(self.parent);
        }
        if let Some(mode) = self.blend {
            blend(&mut w, mode);
        }
        if let Some((mode, set)) = self.overrides {
            let mut overrides = W::default();
            TAGS.boolean(&mut overrides, "bOverride_BlendMode", set);
            if let Some(mode) = mode {
                blend(&mut overrides, mode);
            }
            n(&mut overrides, "None");
            TAGS.structure_with_guid(&mut w, "BasePropertyOverrides", "MaterialInstanceBasePropertyOverrides", &overrides.0);
        }
        if !self.switches.is_empty() {
            let mut elements = W::default();
            for (name, value, set) in &self.switches {
                info(&mut elements, name);
                TAGS.boolean(&mut elements, "Value", *value);
                TAGS.boolean(&mut elements, "bOverride", *set);
                n(&mut elements, "None");
            }
            let mut set = W::default();
            TAGS.structures(&mut set, "StaticSwitchParameters", "StaticSwitchParameter", self.switches.len(), &elements.0);
            n(&mut set, "None");
            TAGS.structure_with_guid(&mut w, "StaticParameters", "StaticParameterSet", &set.0);
        }
        let mut elements = W::default();
        for (name, texture) in &self.textures {
            match self.named {
                Named::Info => info(&mut elements, name),
                Named::Bare => {
                    TAGS.head(&mut elements, "ParameterName", "NameProperty", 8, None);
                    n(&mut elements, name);
                }
            }
            TAGS.head(&mut elements, "ParameterValue", "ObjectProperty", 4, None);
            elements.i32(*texture);
            TAGS.structure_with_guid(&mut elements, "ExpressionGUID", "Guid", &[3; 16]);
            n(&mut elements, "None");
        }
        let mut listed = W::default();
        TAGS.structure(&mut listed, "TextureParameterValues", "TextureParameterValue", &elements.0);
        TAGS.array(&mut w, "TextureParameterValues", if self.misstated { "IntProperty" } else { "StructProperty" }, self.textures.len(), &listed.0);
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

/// A shader map: its hash in the shader library, its quality level, and the parameter that names each texture, if any.
pub type FrozenMap<'a> = ([u8; 20], u8, Vec<Option<&'a str>>);

/// Returns the bytes of the shader maps that a cooked material keeps inline, for [`Material::maps`]. A parameter's name
/// is split as in [`numbered`](crate::numbered).
pub fn inline_maps(maps: &[FrozenMap<'_>]) -> Vec<u8> {
    let mut names = vec!["None"];
    for (stem, _) in maps.iter().flat_map(|(_, _, textures)| textures.iter().flatten()).map(|name| parted(name)) {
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
                let (stem, number) = parted(name);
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

fn blend(w: &mut W, mode: &str) {
    TAGS.head(w, "BlendMode", "ByteProperty", 8, Some("EBlendMode"));
    n(w, mode);
}

fn n(w: &mut W, name: &str) {
    TAGS.name(w, name);
}

fn cached(w: &mut W, scalars: &[&str], textures: &[(&str, i32)], unnamed: usize, misstated: bool) {
    let mut parameters = W::default();
    let names: [Vec<&str>; 3] = [scalars.to_vec(), Vec::new(), textures.iter().map(|(name, _)| *name).collect()];
    // The engine leaves out an entry without parameters.
    for (at, names) in names.iter().enumerate().filter(|(_, names)| !names.is_empty()) {
        let mut infos = W::default();
        for name in names {
            info_fields(&mut infos, name);
        }
        let mut entry = W::default();
        TAGS.structures(&mut entry, "ParameterInfos", "MaterialParameterInfo", names.len(), &infos.0);
        n(&mut entry, "None");
        n(&mut parameters, "RuntimeEntries");
        n(&mut parameters, "StructProperty");
        parameters.i32(entry.0.len() as i32).i32(at as i32);
        n(&mut parameters, "MaterialCachedParameterEntry");
        parameters.zeros(16).u8(0);
        parameters.0.extend(&entry.0);
    }
    TAGS.array(&mut parameters, "ScalarValues", "FloatProperty", scalars.len(), &0.5f32.to_le_bytes().repeat(scalars.len()));
    let defaults: Vec<u8> = textures.iter().map(|(_, texture)| *texture).chain(std::iter::repeat_n(0, unnamed)).flat_map(i32::to_le_bytes).collect();
    TAGS.array(&mut parameters, "TextureValues", if misstated { "IntProperty" } else { "ObjectProperty" }, textures.len() + unnamed, &defaults);
    n(&mut parameters, "None");
    let mut data = W::default();
    TAGS.structure_with_guid(&mut data, "Parameters", "MaterialCachedParameters", &parameters.0);
    n(&mut data, "None");
    TAGS.structure_with_guid(w, "CachedExpressionData", "MaterialCachedExpressionData", &data.0);
}

fn info_fields(w: &mut W, name: &str) {
    TAGS.head(w, "Name", "NameProperty", 8, None);
    n(w, name);
    TAGS.head(w, "Association", "ByteProperty", 8, Some("EMaterialParameterAssociation"));
    n(w, "None");
    n(w, "None");
}

fn info(w: &mut W, name: &str) {
    let mut info = W::default();
    info_fields(&mut info, name);
    TAGS.structure_with_guid(w, "ParameterInfo", "MaterialParameterInfo", &info.0);
}
