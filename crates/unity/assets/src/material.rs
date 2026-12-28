// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use urtext_cursor::Refused;
use urtext_trees::{Reference, Struct, Value};

use crate::fields::{struct_of_floats, within, Found, Needs};

/// What a surface looks like (`Material`): a shader, and a value for each property that it asks for. A material often keeps
/// properties of shaders it had before, which its shader does not read.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Material<'v> {
    /// Its name.
    pub name: &'v str,
    /// The [`Shader`](crate::Shader) that draws it.
    pub shader: Option<Reference>,
    /// The keywords that select a variant of the shader.
    pub keywords: Vec<&'v str>,
    /// When it is drawn: materials of a lower number come first. `None` if the shader says it.
    pub queue: Option<u32>,
    /// The textures, by the names of the properties.
    pub textures: Vec<TextureProperty<'v>>,
    /// The numbers and switches, by the names of the properties.
    pub floats: Vec<(&'v str, f32)>,
    /// The whole numbers, by the names of the properties. Engines before Unity 2021 have none.
    pub integers: Vec<(&'v str, i32)>,
    /// The colours and vectors, by the names of the properties: red, green, blue and alpha, as they were set.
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

    /// Reads `object` as a material. Returns `None` if it is of another class.
    pub fn read(object: &Struct<'v>) -> Result<Option<Material<'v>>, Refused> {
        if object.type_name() != "Material" {
            return Ok(None);
        }
        let object = Found::of(object);
        let queue = match object.need("m_CustomRenderQueue")? {
            Value::Int(queue @ -1..=0x7fff_ffff) => queue.try_into().ok(),
            _ => return Err(Refused::Malformed("m_CustomRenderQueue")),
        };
        let saved = Found::of(&object.part("m_SavedProperties")?);
        Ok(Some(Material {
            name: object.text("m_Name")?,
            shader: object.reference("m_Shader")?,
            keywords: keywords(&object)?,
            queue,
            textures: textures(&saved)?,
            floats: values(&saved, "m_Floats", |value| if let Value::Float(float) = value { Some(float) } else { None })?,
            integers: if saved.has("m_Ints") {
                values(&saved, "m_Ints", |value| if let Value::Int(number) = value { number.try_into().ok() } else { None })?
            } else {
                Vec::new()
            },
            colours: values(&saved, "m_Colors", |value| if let Value::Struct(colour) = value { struct_of_floats(&colour) } else { None })?,
        }))
    }
}

// Unity 2021.2 made an array of what was one text.
fn keywords<'v>(object: &Found<'v>) -> Result<Vec<&'v str>, Refused> {
    const VALID: &str = "m_ValidKeywords";
    if !object.has(VALID) {
        return Ok(object.text("m_ShaderKeywords")?.split_ascii_whitespace().collect());
    }
    object.array(VALID)?.iter().map(|keyword| if let Value::Text(keyword) = keyword { Ok(keyword) } else { Err(Refused::Malformed(VALID)) }).collect()
}

fn textures<'v>(saved: &Found<'v>) -> Result<Vec<TextureProperty<'v>>, Refused> {
    const TEXTURES: &str = "m_TexEnvs";
    let each = |(name, value)| {
        let Value::Struct(value) = value else { return Err(Refused::Malformed(TEXTURES)) };
        Ok(TextureProperty { name, texture: value.reference("m_Texture")?, scale: value.floats("m_Scale")?, offset: value.floats("m_Offset")? })
    };
    saved.entries(TEXTURES)?.map(|entry| within(TEXTURES, entry.and_then(each))).collect()
}

fn values<'v, T>(saved: &Found<'v>, name: &'static str, read: impl Fn(Value<'v>) -> Option<T>) -> Result<Vec<(&'v str, T)>, Refused> {
    let each = |(key, value)| read(value).map(|value| (key, value)).ok_or(Refused::Malformed(name));
    saved.entries(name)?.map(|entry| entry.and_then(each)).collect()
}
