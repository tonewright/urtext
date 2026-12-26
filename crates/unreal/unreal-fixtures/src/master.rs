// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::nameless::nameless;
use crate::{Bundle, Engine, Held, Shown, Slot, Tagged, Typed, Usmap, W};

const NAMES: [&str; 20] = [
    "/Game/Hats/Top", "None", "Roughness", "BaseColor", "NormalMap", "/Game/Hats/T_Felt", "T_Felt", "RuntimeEntries", "StructProperty", "MaterialCachedParameterEntry",
    "ParameterInfoSet", "SetProperty", "Name", "NameProperty", "TextureValues", "ArrayProperty", "SoftObjectProperty", "TwoSided", "BoolProperty", "/Game/Hats/T_Felt.T_Felt",
];
const TYPES: u16 = 8;

/// The master material `/Game/Hats/Top` of Unreal 5, which lists its parameters after its properties.
pub struct Master {
    /// The engine that cooked it.
    pub engine: Engine,
    /// Whether properties are written with their names, in the tags used before Unreal 5.4.
    pub named: bool,
    /// The names of its scalar parameters.
    pub scalars: Vec<&'static str>,
    /// Its texture parameters, and whether each has a default, which is always `/Game/Hats/T_Felt`.
    pub textures: Vec<(&'static str, bool)>,
    /// The number of further, empty texture defaults.
    pub unnamed: usize,
}

impl Master {
    /// Returns the mappings for a material without property names.
    pub fn mappings() -> Usmap {
        const NAME: Typed = Typed::Plain(5);
        const INFO: Typed = Typed::Struct("MaterialParameterInfo");
        let cached: Vec<Slot> = vec![(0, TYPES as u8, "RuntimeEntries", Typed::Struct("MaterialCachedParameterEntry")), (TYPES, 1, "TextureValues", Typed::Array(&Typed::Plain(17)))];
        Usmap {
            structs: vec![
                ("Material", None, 1, vec![(0, 1, "TwoSided", Typed::Plain(1))]),
                ("MaterialCachedExpressionData", None, TYPES + 1, cached),
                ("MaterialCachedParameterEntry", None, 1, vec![(0, 1, "ParameterInfoSet", Typed::Set(&INFO))]),
                ("MaterialParameterInfo", None, 1, vec![(0, 1, "Name", NAME)]),
            ],
            ..Usmap::default()
        }
    }

    /// Returns the size in bytes of its properties, which its cached parameters follow.
    pub fn properties(&self) -> usize {
        // With names: a boolean's tag and value, then the name `None`. Without: the header and the value. The first 4
        // bytes say that no GUID follows.
        4 + if self.named { 8 + 8 + 8 + 2 + 8 } else { 2 + 1 }
    }

    /// Returns the package.
    pub fn bundle(&self) -> Bundle {
        let tags = Tagged(&NAMES);
        let name = |name: &str| {
            let mut w = W::default();
            tags.name(&mut w, name);
            w.0
        };
        let end = name("None");
        let infos = |names: &[&str]| -> Vec<u8> {
            let each = |held: &&str| match self.named {
                true => [name("Name"), name("NameProperty"), 8i32.to_le_bytes().to_vec(), vec![0; 5], name(held), end.clone()].concat(),
                false => [nameless(&[(0, false)]), name(held)].concat(),
            };
            [vec![0; 4], (names.len() as i32).to_le_bytes().to_vec(), names.iter().flat_map(each).collect()].concat()
        };
        let textures: Vec<&str> = self.textures.iter().map(|(name, _)| *name).collect();
        let entries = [(0, infos(&self.scalars)), (3, infos(&textures))];
        let bare = [name("None"), if self.engine == Engine::Five0 { vec![] } else { name("None") }, vec![0; 4]].concat();
        let felt = match self.engine {
            Engine::Five0 => [name("/Game/Hats/T_Felt.T_Felt"), vec![0; 4]].concat(),
            _ => [name("/Game/Hats/T_Felt"), name("T_Felt"), vec![0; 4]].concat(),
        };
        let defaults: Vec<&[u8]> = self.textures.iter().map(|&(_, held)| if held { &felt[..] } else { &bare[..] }).chain((0..self.unnamed).map(|_| &bare[..])).collect();
        let mut w = W::default();
        if self.named {
            tags.boolean(&mut w, "TwoSided", true);
            w.0.extend(&end);
            w.i32(0).i32(1);
            for (index, infos) in &entries {
                let set = [name("ParameterInfoSet"), name("SetProperty"), (infos.len() as i32).to_le_bytes().to_vec(), vec![0; 4], name("StructProperty"), vec![0], infos.clone(), end.clone()].concat();
                let from = w.0.len();
                tags.structure(&mut w, "RuntimeEntries", "MaterialCachedParameterEntry", &set);
                w.0[from + 20] = *index as u8;
            }
            tags.array(&mut w, "TextureValues", "SoftObjectProperty", defaults.len(), &defaults.concat());
            w.0.extend(&end);
        } else {
            w.0.extend([nameless(&[(0, false)]), vec![1]].concat());
            w.i32(0).i32(1);
            let slots = [(0, false), (1, true), (3, textures.is_empty()), (u32::from(TYPES), false)];
            w.0.extend(nameless(&slots));
            entries.iter().filter(|(index, _)| *index == 0 || !textures.is_empty()).for_each(|(_, infos)| w.0.extend([&nameless(&[(0, false)])[..], infos].concat()));
            w.i32(defaults.len() as i32).0.extend(defaults.concat());
        }
        // The number of inline shader maps.
        w.i32(0);
        Bundle {
            engine: self.engine,
            path: NAMES[0],
            names: NAMES[1..].to_vec(),
            exports: vec![Shown { name: "Made", outer: Held::Nothing, class: Held::Script("/Script/Engine/Material"), public: None, flags: 0, data: w.0 }],
            stated: (self.engine == Engine::Five0).then_some(1004),
            flags: if self.named { 0x8000_0000 } else { 0x8000_2000 },
            ..Bundle::default()
        }
    }
}
