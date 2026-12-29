// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::{HashMap, HashSet};

use urtext_cursor::Refused;
use urtext_fields::Fields;
use urtext_names::{enumerated, folded};
use urtext_packages::{Body, Object, Property, Reference, Tag, Value};

use crate::stated::Stated;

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
const PART: &str = "a material's texture defaults";
const DEFAULTS: Refused = Refused::Malformed(PART);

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
    /// How it is blended with what is behind it (`BLEND_Masked`, or a number if the mode has no name). `None` if it does not
    /// state that, which makes a material opaque, or if what it states does not read.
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
        let mut c = Body::of(object)?;
        if object.is_a(&[MASTER]) {
            return master(&mut c).map(Some);
        }
        let (mut instance, mut blend) = (Material::default(), None);
        c.properties(|tag| {
            if tag.is("Parent") {
                instance.parent = tag.object()?.map(Reference::into_owned);
            } else if tag.is("BlendMode") {
                blend = blended(&tag);
            } else if tag.is("BasePropertyOverrides") {
                instance.blend = overridden(&tag);
            } else if ["StaticParameters", "StaticParametersRuntime"].iter().any(|name| tag.is(name)) {
                tag.fields(|set| if set.is("StaticSwitchParameters") { set.elements(|element| {
                    instance.switches.extend(switch(&element)?);
                    Ok(())
                }) } else { Ok(()) })?;
            } else if tag.is("TextureParameterValues") {
                tag.elements(|element| {
                    instance.textures.extend(parameter(&element)?);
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

fn blended(tag: &Tag) -> Option<String> {
    match tag.value() {
        Ok(None) => Some(OPAQUE.to_string()),
        Ok(Some(Value::Name(mode))) => Some(enumerated(&mode).to_string()),
        Ok(Some(Value::Int(mode))) => Some(mode.to_string()),
        _ => None,
    }
}

fn overridden(overrides: &Tag) -> Option<String> {
    let (mut set, mut blend) = (false, Some(OPAQUE.to_string()));
    let read = overrides.fields(|field| {
        if field.is("bOverride_BlendMode") {
            set = field.boolean()?;
        } else if field.is("BlendMode") {
            blend = blended(&field);
        }
        Ok(())
    });
    blend.filter(|_| set && read.is_ok())
}

fn master(c: &mut Body) -> Result<Material, Refused> {
    let (textures, unnamed) = (if c.versions().five() { FIVES_TEXTURES } else { FOURS_TEXTURES }, c.object().header().unversioned());
    let (cached, blend) = cached(c)?;
    let all = Stated::new(&cached, PART);
    // Unreal 4 nests the cached parameters in a struct of their own.
    let held = all.value("Parameters", 0).map_or(Ok(all), |nested| structure(nested, unnamed))?;
    let infos = match held.value("RuntimeEntries", textures) {
        Some(entry) => {
            let entry = structure(entry, unnamed)?;
            [entry.list("ParameterInfoSet")?, entry.list("ParameterInfos")?].concat()
        }
        None => Vec::new(),
    };
    let defaults = held.list("TextureValues")?;
    if infos.len() != defaults.len() {
        return Err(Refused::Malformed("the count of a material's texture defaults"));
    }
    let named = |info| if let Some(Value::Name(name)) = Stated::of(info, PART)?.value("Name", 0) { Ok(name.to_string()) } else { Err(DEFAULTS) };
    let textures = infos.iter().zip(defaults).map(|(info, default)| Ok(TextureParameter { name: named(info)?, texture: bound(default)?, default: true }));
    Ok(Material { parent: None, textures: textures.collect::<Result<_, Refused>>()?, switches: Vec::new(), blend, master: true })
}

// The cached data of a material's expressions, a property in Unreal 4 and after the properties in Unreal 5, and how the
// material is blended.
fn cached<'p>(c: &mut Body<'p>) -> Result<(Vec<Property<'p>>, Option<String>), Refused> {
    let (mut held, mut blend) = (None, None);
    c.properties(|tag| {
        if tag.is("CachedExpressionData") {
            held = Some(tag.value()?.unwrap_or(Value::Struct(Vec::new())));
        } else if tag.is("BlendMode") {
            blend = blended(&tag);
        }
        Ok(())
    })?;
    let held = match held {
        Some(Value::Struct(held)) => held,
        Some(_) => return Err(DEFAULTS),
        None if c.versions().five() && c.bool()? => c.structure(CACHED)?,
        None => Vec::new(),
    };
    Ok((held, blend))
}

// Without property names, a struct that is all zeros is not read. With them, one that did not read is damaged.
fn structure<'v, 'p>(value: &'v Value<'p>, unnamed: bool) -> Result<Stated<'v, 'p>, Refused> {
    if unnamed && matches!(value, Value::Unread(_)) { Ok(Stated::new(&[], PART)) } else { Stated::of(value, PART) }
}

// A parameter's default is an object in Unreal 4. In Unreal 5 it is the path of one, which the package may not import.
fn bound(default: &Value) -> Result<Option<Reference<'static>>, Refused> {
    match default {
        Value::Object(texture) => Ok(texture.clone().map(Reference::into_owned)),
        Value::Soft(path) if path.is_empty() || path == "None" => Ok(None),
        Value::Soft(path) => {
            let (package, name) = path.split_once('.').ok_or(DEFAULTS)?;
            Ok(Some(Reference::imported(None, package.to_string(), name.to_string())))
        }
        _ => Err(DEFAULTS),
    }
}

fn switch(element: &Tag) -> Result<Option<Switch>, Refused> {
    let (mut name, mut value, mut set) = (None, false, true);
    element.fields(|field| {
        if field.is("ParameterInfo") {
            name = info(&field)?;
        } else if field.is("Value") {
            value = field.boolean()?;
        } else if field.is("bOverride") {
            set = field.boolean()?;
        }
        Ok(())
    })?;
    Ok(name.filter(|_| set).map(|name| Switch { name, on: value }))
}

fn info(field: &Tag) -> Result<Option<String>, Refused> {
    let mut name = None;
    field.fields(|info| {
        if info.is("Name") {
            name = Some(info.name()?.into_owned());
        }
        Ok(())
    })?;
    Ok(name)
}

fn parameter(element: &Tag) -> Result<Option<TextureParameter>, Refused> {
    let (mut name, mut texture) = (None, None);
    element.fields(|field| {
        if field.is("ParameterInfo") {
            name = info(&field)?;
        } else if field.is("ParameterName") {
            name = Some(field.name()?.into_owned());
        } else if field.is("ParameterValue") {
            texture = field.object()?.map(Reference::into_owned);
        }
        Ok(())
    })?;
    Ok(name.map(|name| TextureParameter { name, texture, default: false }))
}
