// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::property::{self, Tag};
use crate::stated::Of;
use crate::{Package, Reference};
use urtext_cursor::{Cursor, Refused};

const CLASS: &str = "MaterialInstanceConstant";
const MASTER: &str = "Material";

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

    /// The material instance or material `package` exports, read from its `uexp`; none where it exports neither.
    pub fn read(package: &Package, uexp: &[u8]) -> Result<Option<MaterialInstance>, Refused> {
        if let Some(export) = package.exported(MASTER) {
            package.four()?;
            return master(package.data(export, uexp)?, package, property::of(package, export)).map(Some);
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

fn master(data: &[u8], package: &Package, of: Of) -> Result<MaterialInstance, Refused> {
    let (mut entries, mut defaults): (Vec<Vec<String>>, Vec<i32>) = (Vec::new(), Vec::new());
    property::stated(&mut Cursor::new(data), package, of, |tag| {
        if !tag.is(package, "CachedExpressionData") {
            return Ok(());
        }
        tag.fields(package, |cached| {
            if !cached.is(package, "Parameters") {
                return Ok(());
            }
            cached.fields(package, |field| {
                if field.is(package, "RuntimeEntries") {
                    let mut names = Vec::new();
                    field.fields(package, |entry| {
                        if entry.is(package, "ParameterInfos") {
                            entry.elements(package, |element| {
                                names.push(info(&element, package)?.unwrap_or_default());
                                Ok(())
                            })?;
                        }
                        Ok(())
                    })?;
                    entries.push(names);
                } else if field.is(package, "TextureValues") {
                    defaults = field.objects()?;
                }
                Ok(())
            })
        })
    })?;
    // The engine lists a material's runtime parameters by type, scalars, vectors, then textures.
    let names = entries.get(2).cloned().unwrap_or_default();
    if names.len() != defaults.len() {
        return Err(Refused::Layout("a material's texture defaults, named otherwise than they are listed"));
    }
    let textures = names.into_iter().zip(defaults).map(|(name, texture)| TextureParameter { name, texture: referred(package, texture) }).collect();
    Ok(MaterialInstance { parent: None, textures, switches: Vec::new(), master: true })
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
