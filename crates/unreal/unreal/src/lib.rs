// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reads the files of games made with Unreal Engine, without the engine. This is the crate a tool depends on; the other
//! `urtext-*` crates are its parts.
//!
//! 1. [`archives`] sorts a folder's files into paks and IoStore containers. Each is [opened](Archive::open) with the
//!    caller's keys, then [mounted](Mounted::mount).
//! 2. A [`Game`] is the mounted files and how its packages depart from the stock engine's. Any number of threads can
//!    read it, each with its own [`Worker`].
//! 3. [`Game::package`] reads a package's [header](Header), and [`Opened::load`] the rest.
//! 4. Each [`Object`] of a [`Package`] gives its [properties](Object::properties). [`Texture::read`],
//!    [`Material::read`], [`SkeletalMesh::read`], [`StaticMesh::read`], [`Skeleton::read`], [`AnimSequence::read`] and
//!    [`AnimMontage::read`] each read an object of their class.
//! 5. [`Streams`] reads pixels, vertices and movement when they are asked for, as they mostly lie in other files.
//!
//! Whatever cannot be read fails with [`Refused`], which says why. Nothing is guessed.

#![warn(missing_debug_implementations)]

mod apart;
mod game;
mod opened;
mod shared;
mod worker;

pub use game::Game;
pub use opened::{Loaded, Opened, Streams};
pub use read_at::{Handles, OnDisk, ReadAt};
pub use urtext_mounted::{archives, is_archive, All, Archive, Key, Keys, Mounted, NotAKey, PakDepartures, Refused};
pub use urtext_classes::{AnimMontage, AnimSequence, Material, SkeletalMesh, Skeleton, StaticMesh, Texture};
pub use urtext_packages::{find_value, DataTable, Departures, Export, Guid, Header, Mappings, Name, Numbers, Object, Package, Property, Reference, Row, Value};
pub use worker::Worker;

/// The parts of a [`Package`], a [`Header`] read without a [`Game`], and what a game states about all its packages.
pub mod packages {
    pub use urtext_mappings::{Field, Kind, Schema, Shape};
    pub use urtext_packages::{find_value_by, Frozen, Scripts, Shared};
}

/// Reads single files and chunks of a game's archives, for data that is in no package.
pub mod files {
    pub use urtext_mounted::{safe_path, ChunkId, ChunkKind, Keep, KeptNames, Member, PackageId, Ranges, Reader};
}

/// The parts of a [`Texture`], a [`Material`] and a mesh.
pub mod assets {
    pub use urtext_classes::{dxgi, texture_parameter_of, Bone, Buffers, Influence, InlineMap, Level, Lod, MorphTarget, Morphs, Moved, Movement, Pose, Section, Slot, Switch, TextureParameter, Unprep};
    pub use urtext_packages::Place;
}

/// The parts of an [`AnimSequence`] and an [`AnimMontage`], and what plays them.
pub mod animation {
    pub use urtext_classes::{Additive, At, Clip, Event, MontageSection, MontageTrack, Player, Segment};
}

/// Shader libraries, and the textures a shader binds.
pub mod shaders {
    pub use crate::shared::Shaders;
    pub use urtext_shaders::{texture_binds, ShaderCode, ShaderLibrary, TextureBind};
}

/// How the engine names packages and their files, compares names and spells enumeration values.
pub mod names {
    pub use urtext_names::{enumerated, folded, game_parts, game_path, game_spelling, one_name, package_stem, part_stem, PACKAGES, PARTS};
}

#[cfg(test)]
mod tests;

#[cfg(doctest)]
#[doc = include_str!("../../../../README.md")]
struct Readme;
