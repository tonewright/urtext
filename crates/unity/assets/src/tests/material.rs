// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use urtext_cursor::Refused;
use urtext_trees::Reference;
use urtext_unity_fixtures::{shader, MadeMaterial};

use super::with;
use crate::{Material, Shader, TextureProperty};

const NOTHING: [&str; 2] = ["Material", "Material"];

fn made() -> MadeMaterial {
    MadeMaterial {
        keywords: "_RIM  _WOOL ",
        queue: 2450,
        textures: vec![("_MainTex", 28, [1.0, 2.0, 0.5, 0.25]), ("_Mask", 0, [1.0, 1.0, 0.0, 0.0])],
        floats: vec![("_Cutoff", 0.5)],
        integers: vec![("_Layer", -3)],
        colours: vec![("_Color", [1.0, 0.5, 0.25, 0.0]), ("_Rim", [2.0, 0.0, 0.0, 1.0])],
    }
}

fn read<R>(made: &MadeMaterial, changed: [&str; 2], read: impl FnOnce(Result<Material, Refused>) -> R) -> R {
    with(Material::CLASSES[0], &made.bytes(), changed, |object| read(Material::read(object).map(|material| material.expect("is a material"))))
}

#[test]
fn a_material_gives_its_shader_and_each_property() {
    read(&made(), NOTHING, |wool| {
        let (wool, object) = (wool.expect("reads"), |id| Some(Reference { file: 0, id }));
        assert_eq!((wool.name, wool.shader, wool.queue), ("Wool", object(48), Some(2450)));
        assert_eq!(wool.keywords, ["_RIM", "_WOOL"]);
        let main = TextureProperty { name: "_MainTex", texture: object(28), scale: [1.0, 2.0], offset: [0.5, 0.25] };
        assert_eq!(wool.textures, [main, TextureProperty { name: "_Mask", texture: None, scale: [1.0; 2], offset: [0.0; 2] }]);
        assert_eq!((wool.floats, wool.integers), (vec![("_Cutoff", 0.5)], vec![("_Layer", -3)]));
        assert_eq!(wool.colours, [("_Color", [1.0, 0.5, 0.25, 0.0]), ("_Rim", [2.0, 0.0, 0.0, 1.0])]);
    });
}

#[test]
fn a_material_can_leave_its_queue_to_the_shader() {
    let queue = |queue| read(&MadeMaterial { queue, ..made() }, NOTHING, |wool| wool.map(|wool| wool.queue));
    assert_eq!([-1, 0, -2].map(queue), [Ok(None), Ok(Some(0)), Err(Refused::Malformed("m_CustomRenderQueue"))]);
}

#[test]
fn engines_store_keywords_and_whole_numbers_in_their_own_ways() {
    assert_eq!(read(&made(), ["m_Ints", "m_Others"], |wool| wool.expect("reads").integers.len()), 0);
    let text = "  m_ShaderKeywords: string\n    Array: Array, aligned\n      size: int\n      data: char\n";
    let array = "  m_ValidKeywords: vector\n    Array: Array\n      size: int\n      data: string\n        Array: Array, aligned\n          size: int\n          data: char\n";
    // One keyword of four letters, in place of a text that holds its length and its letters.
    let one = MadeMaterial { keywords: "\x04\0\0\0_RIM", ..made() };
    let mut bytes = one.bytes();
    let at = bytes.windows(4).position(|word| word == b"_RIM").expect("is there");
    bytes[at - 8] = 1;
    with(21, &bytes, [text, array], |object| assert_eq!(Material::read(object).expect("reads").expect("is a material").keywords, ["_RIM"]));
    let other = array.replace("data: string", "data: vector");
    with(21, &bytes, [text, &other], |object| assert_eq!(Material::read(object).err(), Some(Refused::Malformed("m_ValidKeywords"))));
    let bytes = text.replace("string", "vector").replace("char", "UInt8");
    for (wrong, field) in [(bytes, "m_ShaderKeywords"), (text.replace("m_ShaderKeywords", "m_Words"), "m_ValidKeywords")] {
        assert_eq!(read(&one, [text, &wrong], |wool| wool.err()), Some(Refused::Malformed(field)));
    }
}

#[test]
fn a_property_of_another_type_is_refused_by_the_name_of_its_map() {
    let changes = [
        ("second: float", "second: int", "m_Floats"),
        ("second: int", "second: float", "m_Ints"),
        ("a: float", "a: int", "m_Colors"),
        ("r: float", "x: float", "m_Colors"),
        ("m_Scale", "m_Size", "m_TexEnvs"),
        ("first: string", "first: vector", "m_TexEnvs"),
    ];
    for (from, to, map) in changes {
        assert_eq!(read(&made(), [from, to], |wool| wool.err()), Some(Refused::Malformed(map)), "{from}");
    }
}

#[test]
fn a_shader_has_the_name_its_author_gave_it_and_another_class_is_neither() {
    let bytes = shader("Felt/Wool");
    with(Shader::CLASSES[0], &bytes, NOTHING, |object| assert_eq!(Shader::read(object), Ok(Some(Shader { name: "Felt/Wool" }))));
    with(48, &bytes, ["Shader\n", "Hat\n"], |object| assert_eq!(Shader::read(object), Ok(None)));
    with(21, &made().bytes(), ["Material\n", "Hat\n"], |object| assert_eq!(Material::read(object), Ok(None)));
}
