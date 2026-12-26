// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::property::{self, Tag};
use crate::stated::Of;
use crate::value::Walk;
use crate::{Export, Package, Property, Reference, Value};
use urtext_cursor::{Cursor, Refused};
use urtext_names::one_name;

const CLASS: &str = "MaterialInstanceConstant";
const MASTER: &str = "Material";

// Which of a material's parameters its textures are, as it lists them by type: after its scalars and its vectors, and in
// Unreal 5 its vectors of doubles.
const FOURS_TEXTURES: u32 = 2;
const FIVES_TEXTURES: u32 = 3;
const DEFAULTS: Refused = Refused::Layout("a material's texture defaults");

/// The classes a material's package exports one of: an instance, or the material it overrides.
pub const CLASSES: [&str; 2] = [CLASS, MASTER];

/// A cooked `UMaterialInstanceConstant`, the material it overrides and each texture it binds by parameter in the
/// order it states them, a parameter it leaves alone taking its parent's; or a cooked `UMaterial`, which overrides
/// none, and each texture parameter's default.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct MaterialInstance {
    /// The material or instance it overrides, where it names one.
    pub parent: Option<Reference<'static>>,
    /// The textures it sets.
    pub textures: Vec<TextureParameter>,
    /// Each static switch it overrides, by name, and whether it is on: what the shader it draws with is compiled for.
    pub switches: Vec<(String, bool)>,
    /// Whether it is a material, whose textures are its parameters' defaults.
    pub master: bool,
}

/// A texture parameter a material instance sets: the parameter's name and the texture it binds, none where it binds
/// none.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct TextureParameter {
    /// The parameter's name, as the material's author named it (`BaseColor`, `MaskTex`).
    pub name: String,
    /// The texture it binds.
    pub texture: Option<Reference<'static>>,
}

impl MaterialInstance {
    /// Whether `package` exports a material instance or a material.
    pub fn in_package(package: &Package) -> bool {
        CLASSES.iter().any(|class| package.exported(class).is_some())
    }

    /// The material instance or material `package` exports, read from its `uexp`; none where it exports neither. A material
    /// that says it keeps nothing of its parameters, as one of Unreal 5 may, is one without textures.
    pub fn read(package: &Package, uexp: &[u8]) -> Result<Option<MaterialInstance>, Refused> {
        if let Some(export) = package.exported(MASTER) {
            return master(package.data(export, uexp)?, package, export).map(Some);
        }
        let Some(export) = package.exported(CLASS) else { return Ok(None) };
        let mut instance = MaterialInstance::default();
        property::stated(&mut Cursor::new(package.data(export, uexp)?), package, property::of(package, export), |tag| {
            if tag.is(package, "Parent") {
                instance.parent = referred(package, tag.object()?);
            } else if ["StaticParameters", "StaticParametersRuntime"].iter().any(|name| tag.is(package, name)) {
                tag.fields(package, |set| {
                    if set.is(package, "StaticSwitchParameters") {
                        set.elements(package, |element| {
                            instance.switches.extend(switch(&element, package)?);
                            Ok(())
                        })?;
                    }
                    Ok(())
                })?;
            } else if tag.is(package, "TextureParameterValues") {
                tag.elements(package, |element| {
                    instance.textures.extend(parameter(&element, package)?);
                    Ok(())
                })?;
            }
            Ok(())
        })?;
        Ok(Some(instance))
    }
}

fn referred(package: &Package, index: i32) -> Option<Reference<'static>> {
    package.reference(index).map(Reference::into_owned)
}

fn master(data: &[u8], package: &Package, export: &Export) -> Result<MaterialInstance, Refused> {
    let (cached, runtime) = (cached(&mut Cursor::new(data), package, export)?, if package.versions.five() { FIVES_TEXTURES } else { FOURS_TEXTURES });
    // Unreal 4 keeps what is cached of its parameters in a struct of its own.
    let cached = match value(&cached, "Parameters", 0) {
        Some(_) => structure(package, &cached, "Parameters", 0)?.unwrap_or_default(),
        None => &cached,
    };
    let infos = match structure(package, cached, "RuntimeEntries", runtime)? {
        Some(entry) => [listed(entry, "ParameterInfoSet")?, listed(entry, "ParameterInfos")?].concat(),
        None => Vec::new(),
    };
    let defaults = listed(cached, "TextureValues")?;
    if infos.len() != defaults.len() {
        return Err(Refused::Layout("a material's texture defaults, named otherwise than they are listed"));
    }
    let named = |info: &Value| match info {
        Value::Struct(info) => match value(info, "Name", 0) {
            Some(Value::Name(name)) => Ok(name.to_string()),
            _ => Err(DEFAULTS),
        },
        _ => Err(DEFAULTS),
    };
    let textures = infos.iter().zip(defaults).map(|(info, default)| Ok(TextureParameter { name: named(info)?, texture: bound(default)? }));
    Ok(MaterialInstance { parent: None, textures: textures.collect::<Result<_, Refused>>()?, switches: Vec::new(), master: true })
}

// What the engine keeps of a material's expressions: a property in Unreal 4, and after them all in Unreal 5.
fn cached<'p>(c: &mut Cursor, package: &'p Package, export: &Export) -> Result<Vec<Property<'p>>, Refused> {
    let mut held = None;
    property::tagged(c, package, export, |tag| {
        if tag.is(package, "CachedExpressionData") {
            held = Some(tag.value(package)?.unwrap_or(Value::Struct(Vec::new())));
        }
        Ok(())
    })?;
    match held {
        Some(Value::Struct(held)) => Ok(held),
        Some(_) => Err(DEFAULTS),
        None if package.versions.five() && c.bool()? => {
            let schema = package.mappings.and_then(|mappings| mappings.schema("MaterialCachedExpressionData"));
            Walk::new(package, c.left()).fields(c, Of { schema, object: false }, 0)
        }
        None => Ok(Vec::new()),
    }
}

fn value<'v, 'p>(held: &'v [Property<'p>], name: &str, index: u32) -> Option<&'v Value<'p>> {
    held.iter().find(|property| property.index == index && one_name(&property.name, name)).map(|property| &property.value)
}

// The struct `held` states as `name`, none where it states none: every value of it is then the engine's own.
fn structure<'v, 'p>(package: &Package, held: &'v [Property<'p>], name: &str, index: u32) -> Result<Option<&'v [Property<'p>]>, Refused> {
    match value(held, name, index) {
        Some(Value::Struct(fields)) => Ok(Some(fields)),
        None => Ok(None),
        // One of nothing but zeros; where a tag stated it, one that did not read.
        Some(Value::Unread(_)) if package.unversioned => Ok(None),
        Some(_) => Err(DEFAULTS),
    }
}

fn listed<'v, 'p>(held: &'v [Property<'p>], name: &str) -> Result<&'v [Value<'p>], Refused> {
    match value(held, name, 0) {
        Some(Value::Array(elements)) => Ok(elements),
        None => Ok(&[]),
        Some(_) => Err(DEFAULTS),
    }
}

// A parameter's default: an object in Unreal 4, and in Unreal 5 the path of one, which its package may not import.
fn bound(default: &Value) -> Result<Option<Reference<'static>>, Refused> {
    match default {
        Value::Object(texture) => Ok(texture.clone().map(Reference::into_owned)),
        Value::Soft(path) if path.is_empty() || path == "None" => Ok(None),
        Value::Soft(path) => {
            let (package, name) = path.split_once('.').ok_or(DEFAULTS)?;
            Ok(Some(Reference::Imported { class: None, package: package.to_string().into(), name: name.to_string().into() }))
        }
        _ => Err(DEFAULTS),
    }
}

fn switch(element: &Tag, package: &Package) -> Result<Option<(String, bool)>, Refused> {
    let (mut name, mut value, mut set) = (None, false, true);
    element.fields(package, |field| {
        if field.is(package, "ParameterInfo") {
            name = info(&field, package)?;
        } else if field.is(package, "Value") {
            value = field.boolean()?;
        } else if field.is(package, "bOverride") {
            set = field.boolean()?;
        }
        Ok(())
    })?;
    Ok(name.filter(|_| set).map(|name| (name, value)))
}

fn info(field: &Tag, package: &Package) -> Result<Option<String>, Refused> {
    let mut name = None;
    field.fields(package, |info| {
        if info.is(package, "Name") {
            name = Some(info.name(package)?);
        }
        Ok(())
    })?;
    Ok(name)
}

fn parameter(element: &Tag, package: &Package) -> Result<Option<TextureParameter>, Refused> {
    let (mut name, mut texture) = (None, None);
    element.fields(package, |field| {
        if field.is(package, "ParameterInfo") {
            name = info(&field, package)?;
        } else if field.is(package, "ParameterName") {
            name = Some(field.name(package)?);
        } else if field.is(package, "ParameterValue") {
            texture = referred(package, field.object()?);
        }
        Ok(())
    })?;
    Ok(name.map(|name| TextureParameter { name, texture }))
}
