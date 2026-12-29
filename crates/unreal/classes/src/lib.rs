// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reads the objects of Unreal Engine's own classes from a [`Package`](urtext_packages::Package): textures, skeletal and
//! static meshes, skeletons, animations and materials and, for Unreal 4, the shader maps inside a material.

#![warn(missing_debug_implementations)]

mod animation;
mod buffers;
mod material;
mod mesh;
mod morph;
mod movement;
mod packed;
mod searched;
mod shader_maps;
mod skeleton;
mod stated;
mod static_mesh;
mod stripped;
mod texture;
mod vertices;

pub use animation::{Additive, AnimMontage, AnimSequence, At, Clip, Event, MontageSection, MontageTrack, Player, Segment};
pub use buffers::{Buffers, Influence};
pub use material::{Material, Switch, TextureParameter};
pub use mesh::{Lod, Section, SkeletalMesh, Slot};
pub use morph::{MorphTarget, Morphs};
pub use movement::{Moved, Movement};
pub use shader_maps::{texture_parameter_of, InlineMap};
pub use skeleton::{Bone, Pose, Skeleton};
pub use static_mesh::StaticMesh;
pub use texture::{dxgi, Level, Texture, Unprep};
pub use urtext_cursor::Refused;

#[cfg(test)]
mod tests;
