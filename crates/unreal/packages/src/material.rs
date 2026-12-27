// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::property::{self, Tag};
use crate::stated::Of;
use crate::value::Walk;
use crate::{Export, Header, Object, Property, Reference, Value};
use urtext_cursor::{Cursor, Refused};
use urtext_fields::Fields;
use std::collections::{HashMap, HashSet};
use urtext_names::{enumerated, folded, one_name};

const MASTER: &str = "Material";
// The first mode, which a package leaves out where it is the default.
const OPAQUE: &str = "BLEND_Opaque";
// The most parents that are followed.
const PARENTS: usize = 64;
const CACHED: &str = "MaterialCachedExpressionData";

// The index of the textures among a material's parameters, which it lists by type: scalars and vectors come first and,
// in Unreal 5, vectors of doubles.
const FOURS_TEXTURES: u32 = 2;
const FIVES_TEXTURES: u32 = 3;
const DEFAULTS: Refused = Refused::Malformed("a material's texture defaults");

/// A cooked material (`UMaterial`) or material instance (`UMaterialInstanceConstant`), and its textures by parameter.
/// An instance lists only the parameters it sets, in the order it states them, and [takes](Material::inherit) the others
/// from its parent. A material has no parent, and lists the default of each texture parameter.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Material {
    /// The material or instance that this instance overrides, or `None` if it names none.
    pub parent: Option<Reference<'static>>,
    /// The texture parameters that the instance sets, or the defaults of a material.
    pub textures: Vec<TextureParameter>,
    /// The static switches that the instance overrides, which select the shaders compiled for it. Empty for a material.
    pub switches: Vec<Switch>,
    /// How it is blended with what is behind it (`BLEND_Masked`, or a number if the mode has no name), if it states that. A
    /// material that does not is opaque.
    pub blend: Option<String>,
    /// Whether this is a material rather than an instance.
    pub master: bool,
}

/// A static switch parameter that a material instance overrides.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Switch {
    /// The parameter's name.
    pub name: String,
    /// Whether the switch is on.
    pub on: bool,
}

/// A texture parameter and the texture bound to it.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct TextureParameter {
    /// The parameter's name, as the author of the material named it (`BaseColor`, `MaskTex`).
    pub name: String,
    /// The texture bound to it, or `None` if it binds none. The class of a default in Unreal 5 is not known.
    pub texture: Option<Reference<'static>>,
    /// Whether this is the default of a material, which is often a stand-in, and not set by an instance.
    pub default: bool,
}

impl Material {
    /// The classes that [`Material::read`] reads: material instances, a landscape's own kind of instance, and
    /// materials.
    pub const CLASSES: &[&str] = &["MaterialInstanceConstant", "LandscapeMaterialInstanceConstant", MASTER];

    /// Reads `object` as a material or material instance. Returns `None` if it is neither. A material of Unreal 5 that
    /// keeps no data about its parameters is read as one without textures.
    pub fn read(object: Object) -> Result<Option<Material>, Refused> {
        if !object.is_a(Material::CLASSES) {
            return Ok(None);
        }
        let (package, export) = (object.header(), object.export());
        if object.is_a(&[MASTER]) {
            return master(object.data()?, package, export).map(Some);
        }
        let (mut instance, mut blend) = (Material::default(), None);
        property::stated(&mut Cursor::new(object.data()?), package, property::of(package, export), |tag| {
            if tag.is(package, "Parent") {
                instance.parent = referred(package, tag.object()?);
            } else if tag.is(package, "BlendMode") {
                blend = blended(&tag, package);
            } else if tag.is(package, "BasePropertyOverrides") {
                instance.blend = overridden(&tag, package);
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
        // An instance can also keep the mode that it was cooked with.
        instance.blend = instance.blend.or(blend);
        Ok(Some(instance))
    }

    /// Takes from the parents of this instance what it leaves alone: each texture and switch it does not set, and how it is
    /// blended. The nearest parent goes first. `read` opens the material that a reference names, or returns `None` to end
    /// there. A texture that a parent holds in its own package becomes [`Reference::Unlinked`].
    ///
    /// Parameters are told apart by name alone, so one set for a single layer of a material stands for those of the others.
    pub fn inherit(&mut self, mut read: impl FnMut(&Reference<'static>) -> Option<Material>) {
        let (mut textures, mut switches) = (HashMap::new(), HashSet::new());
        // How many of each are looked up already.
        let mut known = (0, 0);
        let (mut next, mut own, mut followed) = (self.parent.clone(), true, Vec::new());
        while let Some(reference) = next {
            // A damaged file can be its own parent, or that of one before it.
            if followed.len() == PARENTS || followed.contains(&reference) {
                return;
            }
            for (at, held) in self.textures.iter().enumerate().skip(known.0) {
                textures.entry(folded(&held.name).into_owned()).or_insert(at);
            }
            switches.extend(self.switches[known.1..].iter().map(|held| folded(&held.name).into_owned()));
            known = (self.textures.len(), self.switches.len());
            let Some(parent) = read(&reference) else { return };
            // An export is numbered in its own package.
            own = own && matches!(reference, Reference::Exported(_));
            followed.push(reference);
            let told = |held: Reference<'static>| if own || !matches!(held, Reference::Exported(_)) { held } else { Reference::Unlinked };
            for texture in parent.textures {
                let texture = TextureParameter { texture: texture.texture.map(told), ..texture };
                match textures.get(&*folded(&texture.name)) {
                    None => self.textures.push(texture),
                    // One that is set to no texture shows its parent's.
                    Some(&at) if self.textures[at].texture.is_none() => self.textures[at] = texture,
                    Some(_) => {}
                }
            }
            self.switches.extend(parent.switches.into_iter().filter(|switch| !switches.contains(&*folded(&switch.name))));
            self.blend = self.blend.take().or(parent.blend);
            next = parent.parent.map(told);
        }
    }
}

fn blended(tag: &Tag, package: &Header) -> Option<String> {
    match tag.value(package) {
        Ok(None) => Some(OPAQUE.to_string()),
        Ok(Some(Value::Name(mode))) => Some(enumerated(&mode).to_string()),
        Ok(Some(Value::Int(mode))) => Some(mode.to_string()),
        _ => None,
    }
}

fn overridden(overrides: &Tag, package: &Header) -> Option<String> {
    let (mut set, mut blend) = (false, Some(OPAQUE.to_string()));
    let read = overrides.fields(package, |field| {
        if field.is(package, "bOverride_BlendMode") {
            set = field.boolean()?;
        } else if field.is(package, "BlendMode") {
            blend = blended(&field, package);
        }
        Ok(())
    });
    blend.filter(|_| set && read.is_ok())
}


fn referred(package: &Header, index: i32) -> Option<Reference<'static>> {
    package.reference(index).map(Reference::into_owned)
}

fn master(data: &[u8], package: &Header, export: &Export) -> Result<Material, Refused> {
    let ((cached, blend), runtime) = (cached(&mut Cursor::new(data), package, export)?, if package.versions.five() { FIVES_TEXTURES } else { FOURS_TEXTURES });
    // Unreal 4 nests the cached parameters in a struct of their own.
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
        return Err(Refused::Malformed("the count of a material's texture defaults"));
    }
    let named = |info: &Value| match info {
        Value::Struct(info) => match value(info, "Name", 0) {
            Some(Value::Name(name)) => Ok(name.to_string()),
            _ => Err(DEFAULTS),
        },
        _ => Err(DEFAULTS),
    };
    let textures = infos.iter().zip(defaults).map(|(info, default)| Ok(TextureParameter { name: named(info)?, texture: bound(default)?, default: true }));
    Ok(Material { parent: None, textures: textures.collect::<Result<_, Refused>>()?, switches: Vec::new(), blend, master: true })
}

// The cached data of a material's expressions, a property in Unreal 4 and after the properties in Unreal 5, and how the
// material is blended.
fn cached<'p>(c: &mut Cursor, package: &'p Header, export: &Export) -> Result<(Vec<Property<'p>>, Option<String>), Refused> {
    let (mut held, mut blend) = (None, None);
    property::tagged(c, package, export, |tag| {
        if tag.is(package, "CachedExpressionData") {
            held = Some(tag.value(package)?.unwrap_or(Value::Struct(Vec::new())));
        } else if tag.is(package, "BlendMode") {
            blend = blended(&tag, package);
        }
        Ok(())
    })?;
    let held = match held {
        Some(Value::Struct(held)) => held,
        Some(_) => return Err(DEFAULTS),
        None if package.versions.five() && c.bool()? => {
            Walk::new(package, c.left()).fields(c, Of::structure(package.mappings.and_then(|mappings| mappings.schema(CACHED)), CACHED), 0)?
        }
        None => Vec::new(),
    };
    Ok((held, blend))
}

fn value<'v, 'p>(held: &'v [Property<'p>], name: &str, index: u32) -> Option<&'v Value<'p>> {
    held.iter().find(|property| property.index == index && one_name(&property.name, name)).map(|property| &property.value)
}

fn structure<'v, 'p>(package: &Header, held: &'v [Property<'p>], name: &str, index: u32) -> Result<Option<&'v [Property<'p>]>, Refused> {
    match value(held, name, index) {
        Some(Value::Struct(fields)) => Ok(Some(fields)),
        None => Ok(None),
        // Without property names, a struct that is all zeros. With them, one that did not read.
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

// A parameter's default is an object in Unreal 4. In Unreal 5 it is the path of one, which the package may not import.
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

fn switch(element: &Tag, package: &Header) -> Result<Option<Switch>, Refused> {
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
    Ok(name.filter(|_| set).map(|name| Switch { name, on: value }))
}

fn info(field: &Tag, package: &Header) -> Result<Option<String>, Refused> {
    let mut name = None;
    field.fields(package, |info| {
        if info.is(package, "Name") {
            name = Some(info.name(package)?);
        }
        Ok(())
    })?;
    Ok(name)
}

fn parameter(element: &Tag, package: &Header) -> Result<Option<TextureParameter>, Refused> {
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
    Ok(name.map(|name| TextureParameter { name, texture, default: false }))
}
