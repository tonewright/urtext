// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Unreal Engine's cooked packages read without the engine: a package's names, imports and exports, a pak's or a
//! container's, and what its objects hold: any object's properties, a texture's levels, a skeletal or static mesh's
//! sections and buffers, a skeleton, a material instance's textures; and of Unreal 4's, a material's shader maps, a shader library's
//! and what a shader binds. What a game's engine changed is stated by its [`Departures`].

mod batch;
mod buffers;
mod bulk;
mod bundle;
mod departures;
mod library;
mod linked;
mod material;
mod mesh;
mod morph;
mod native;
mod package;
mod properties;
mod property;
mod scripts;
mod shader_code;
mod shader_maps;
mod skeleton;
mod stated;
mod static_mesh;
mod stripped;
mod summary;
mod text;
mod texture;
mod typed;
mod value;
mod vertices;

pub use bc7prep::Header;
pub use buffers::{Buffers, Influence};
pub use bulk::{Payloads, Place};
pub use bundle::Shared;
pub use departures::{Departures, Frozen};
pub use library::{Hash, ShaderLibrary};
pub use material::{MaterialInstance, TextureParameter, CLASSES as MATERIAL_CLASSES};
pub use mesh::{Lod, Section, SkeletalMesh, Slot};
pub use morph::MorphTarget;
pub use package::{Export, Name, Package, Reference};
pub use properties::{find, properties, rows, Property};
pub use scripts::Scripts;
pub use shader_code::{parameter_of, texture_binds, TextureBind};
pub use shader_maps::{inline_maps, InlineMap};
pub use skeleton::{Bone, Pose};
pub use static_mesh::StaticMesh;
pub use texture::{dxgi, Level, Texture, Unprep};
pub use urtext_cursor::{Ranges, Refused};
pub use urtext_mappings::Mappings;
pub use urtext_names::PackageId;
pub use value::Value;

#[cfg(test)]
mod tests;

#[cfg(doctest)]
#[doc = include_str!("../../../../README.md")]
struct Readme;
