// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reads Unreal Engine's cooked packages without the engine.
//!
//! A package comes from a pak or an IoStore container. The crate reads its names, imports and exports, and any object's
//! properties. It also reads textures, skeletal and static meshes, skeletons, animations, materials and data tables and,
//! for Unreal 4, the shader maps inside a material. [`Departures`] states what a game changed in its engine.

#![warn(missing_debug_implementations)]

mod animation;
mod batch;
mod buffers;
mod bulk;
mod bundle;
mod departures;
mod header;
mod linked;
mod material;
mod mesh;
mod morph;
mod movement;
mod native;
mod numbers;
mod object;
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

pub use animation::{Additive, AnimMontage, AnimSequence, At, Clip, Event, MontageSection, MontageTrack, Player, Segment};
pub use buffers::{Buffers, Influence};
pub use bulk::{Payloads, Place};
pub use bundle::Shared;
pub use departures::{Departures, Frozen};
pub use material::{Material, Switch, TextureParameter};
pub use mesh::{Lod, Section, SkeletalMesh, Slot};
pub use morph::{MorphTarget, Morphs};
pub use movement::{Moved, Movement};
pub use header::{Export, Header, Name, Reference};
pub use numbers::Numbers;
pub use object::{Object, Package};
pub use properties::{find_value, find_value_by, DataTable, Property, Row};
pub use scripts::Scripts;
pub use shader_maps::{texture_parameter_of, InlineMap};
pub use skeleton::{Bone, Pose, Skeleton};
pub use static_mesh::StaticMesh;
pub use texture::{dxgi, Level, Texture, Unprep};
pub use urtext_cursor::Refused;
pub use urtext_fields::Guid;
pub use urtext_mappings::Mappings;
pub use urtext_ids::PackageId;
pub use value::Value;

#[cfg(test)]
mod tests;
