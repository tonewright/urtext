// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Unreal Engine's files read without the engine: a game's paks and IoStore containers mounted over each other, and what
//! the packages in them hold, wherever each lies. It is what a tool depends on; the crates under it are its parts.
//!
//! A folder's files become [`archives`], each opened with the caller's keys and [mounted](Mounted::mount). A [`Game`] is what
//! is mounted with how its engine departs, and each thread that reads it keeps a [`Worker`].

mod apart;
mod game;
mod opened;
mod shaders;
mod worker;

pub use game::Game;
pub use opened::{Loaded, Opened, Streams};
pub use read_at::{OnDisk, ReadAt};
pub use urtext_mounted::{archives, Archive, ChunkId, ChunkKind, Guid, Keep, KeptNames, Key, Keys, Member, Mounted, PackageId, PakDepartures, Ranges, Reader, Refused};
pub use urtext_names::{enumerated, folded, game_parts, game_path, game_spelling, one_name};
pub use urtext_packages::{
    dxgi, find, inline_maps, parameter_of, properties, rows, Bone, Buffers, Departures, Export, Frozen, Influence, InlineMap, Level, Lod, Mappings,
    MaterialInstance, MorphTarget, Moved, Movement, Name, Package, Place, Pose, Property, Reference, Row, Section, SkeletalMesh, Slot, StaticMesh, Texture,
    TextureParameter, Value, MATERIAL_CLASSES,
};
pub use urtext_shaders::{texture_binds, ShaderCode, ShaderLibrary, TextureBind};
pub use shaders::Shaders;
pub use worker::Worker;

#[cfg(test)]
mod tests;

#[cfg(doctest)]
#[doc = include_str!("../../../../README.md")]
struct Readme;
