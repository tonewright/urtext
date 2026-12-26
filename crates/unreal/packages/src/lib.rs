// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Unreal Engine's cooked packages read without the engine: a package's names, imports and exports, a pak's or a
//! container's, and what its objects hold: any object's properties, a texture's levels, a skeletal or static mesh's
//! sections and buffers, a skeleton, a material's or an instance's textures; and of Unreal 4's, a material's shader
//! maps. What a game's engine changed is stated by its [`Departures`].

mod batch;
mod buffers;
mod bulk;
mod bundle;
mod departures;
mod linked;
mod material;
mod mesh;
mod morph;
mod movement;
mod native;
mod package;
mod packed;
mod properties;
mod property;
mod scripts;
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
mod versions;
mod vertices;

pub use buffers::{Buffers, Influence};
pub use bulk::{Payloads, Place};
pub use bundle::Shared;
pub use departures::{Departures, Frozen};
pub use material::{MaterialInstance, TextureParameter, CLASSES as MATERIAL_CLASSES};
pub use mesh::{Lod, Section, SkeletalMesh, Slot};
pub use morph::MorphTarget;
pub use movement::{Moved, Movement};
pub use package::{Export, Name, Package, Reference};
pub use properties::{find, properties, rows, Property, Row};
pub use scripts::Scripts;
pub use shader_maps::{inline_maps, parameter_of, InlineMap};
pub use skeleton::{Bone, Pose};
pub use static_mesh::StaticMesh;
pub use texture::{dxgi, Level, Texture, Unprep};
pub use urtext_cursor::{Ranges, Refused};
pub use urtext_mappings::Mappings;
pub use urtext_ids::PackageId;
pub use value::Value;

#[cfg(test)]
mod tests;
