// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use urtext_cursor::Refused;
use urtext_trees::{Reference, Struct, Value};

use crate::fields::{vector, Found, Needs};

/// What a surface looks like (`Material`): a shader, and a value for each property that it asks for. A material often keeps
/// properties of shaders it had before, which its shader does not read.
///
/// It borrows the names from the object that it is read from.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Material<'v> {
    /// Its name.
    pub name: &'v str,
    /// The [`Shader`](crate::Shader) that draws it.
    pub shader: Option<Reference>,
    /// The keywords that select a variant of the shader. Engines before Unity 2021.2 also list those that the shader lacks.
    pub keywords: Vec<&'v str>,
    /// When it is drawn: materials of a lower number come first. `None` if the shader says it.
    pub queue: Option<u32>,
    /// The textures, by the names of the properties.
    pub textures: Vec<TextureProperty<'v>>,
    /// The numbers and switches, by the names of the properties.
    pub floats: Vec<(&'v str, f32)>,
    /// The whole numbers, by the names of the properties. Engines before Unity 2021 store those of
    /// a shader as floats.
    pub integers: Vec<(&'v str, i32)>,
    /// The colours and vectors, by the names of the properties. Only the shader says which of them a property is, and whether a
    /// colour is sRGB.
    pub colours: Vec<(&'v str, [f32; 4])>,
}

/// A texture of a [`Material`].
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct TextureProperty<'v> {
    /// The name of the property (`_MainTex`).
    pub name: &'v str,
    /// The texture, which can be of another class than [`Texture`](crate::Texture), or `None` if none is set.
    pub texture: Option<Reference>,
    /// What the texture coordinates are multiplied by.
    pub scale: [f32; 2],
    /// What is then added to them.
    pub offset: [f32; 2],
}

impl<'v> Material<'v> {
    /// The numbers of the classes that [`Material::read`] reads.
    pub const CLASSES: &'static [i32] = &[21];

    /// Reads `object` as a material of Unity 2019 or later. Returns `None` if it is of another class.
    pub fn read(object: &Struct<'v>) -> Result<Option<Material<'v>>, Refused> {
        if object.type_name() != "Material" {
            return Ok(None);
        }
        let queue = match object.need("m_CustomRenderQueue")? {
            Value::Int(queue @ -1..=0x7fff_ffff) => queue.try_into().ok(),
            _ => return Err(Refused::Malformed("m_CustomRenderQueue")),
        };
        let saved = Found::of(&object.part("m_SavedProperties")?);
        Ok(Some(Material {
            name: object.text("m_Name")?,
            shader: object.reference("m_Shader")?,
            keywords: keywords(object)?,
            queue,
            textures: saved.entries("m_TexEnvs", texture)?,
            floats: saved.entries("m_Floats", |name, value| if let Value::Float(float) = value { Some((name, float)) } else { None })?,
            integers: match saved.has("m_Ints") {
                true => saved.entries("m_Ints", |name, value| if let Value::Int(number) = value { Some((name, number.try_into().ok()?)) } else { None })?,
                false => Vec::new(),
            },
            colours: saved.entries("m_Colors", |name, value| Some((name, vector(value, ["r", "g", "b", "a"])?)))?,
        }))
    }
}

// Unity 2021.2 made an array of what was one text.
fn keywords<'v>(object: &Struct<'v>) -> Result<Vec<&'v str>, Refused> {
    const NAMES: [&str; 2] = ["m_ShaderKeywords", "m_ValidKeywords"];
    let held = object.fields().find_map(|(name, value)| NAMES.into_iter().find(|&wanted| wanted == name).zip(Some(value)));
    match held.ok_or(Refused::Malformed(NAMES[1]))? {
        (_, Value::Text(all)) => Ok(all.split_ascii_whitespace().collect()),
        (name, Value::Array(all)) => all.iter().map(|keyword| if let Value::Text(keyword) = keyword { Ok(keyword) } else { Err(Refused::Malformed(name)) }).collect(),
        (name, _) => Err(Refused::Malformed(name)),
    }
}

fn texture<'v>(name: &'v str, value: Value<'v>) -> Option<TextureProperty<'v>> {
    let Value::Struct(value) = value else { return None };
    Some(TextureProperty { name, texture: value.reference("m_Texture").ok()?, scale: value.vector("m_Scale", ["x", "y"]).ok()?, offset: value.vector("m_Offset", ["x", "y"]).ok()? })
}
