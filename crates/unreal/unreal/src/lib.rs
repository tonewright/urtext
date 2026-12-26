// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Unreal Engine's files read without the engine: a game's paks and IoStore containers mounted over each other, and what
//! the packages in them hold. It is what a tool depends on; the crates under it are its parts.
//!
//! - A folder's files become [`archives`], each [opened](Archive::open) with the caller's keys and
//!   [mounted](Mounted::mount).
//! - A [`Game`] is what is mounted, with how its engine departs from the stock one. Any number of threads read it, each
//!   with a [`Worker`].
//! - [`Game::package`] gives a package [with its header read](Opened), which says what it holds;
//!   [`Opened::load`] reads [the rest](Loaded).
//! - Each [`Object`] of a [`Package`] gives its [properties](Object::properties), and [`Texture::read`],
//!   [`Material::read`], [`SkeletalMesh::read`] and [`StaticMesh::read`] take one.
//! - Pixels and vertices lie apart from the objects, and are read [as they are asked for](Streams).
//!
//! What cannot be read is [`Refused`], with why; nothing is guessed.

#![warn(missing_debug_implementations)]

mod apart;
mod game;
mod opened;
mod shared;
mod worker;

pub use game::Game;
pub use opened::{Loaded, Opened, Streams};
pub use read_at::{OnDisk, ReadAt};
pub use urtext_mounted::{archives, All, Archive, Key, Keys, Mounted, NotAKey, PakDepartures, Refused};
pub use urtext_packages::{
    find_value, DataTable, Departures, Export, Guid, Header, Mappings, Material, Name, Numbers, Object, Package, Property, Reference, Row, SkeletalMesh, StaticMesh, Texture, Value,
};
pub use worker::Worker;

/// What lies in a game's containers, a file or a chunk at a time, for what no package holds.
pub mod files {
    pub use urtext_mounted::{ChunkId, ChunkKind, Keep, KeptNames, Member, PackageId, Ranges, Reader};
}

/// What a [`Texture`], a [`Material`] and a mesh are made of.
pub mod assets {
    pub use urtext_packages::{
        dxgi, find_value_by, texture_parameter_of, Bone, Buffers, Frozen, Influence, InlineMap, Level, Lod, MorphTarget, Morphs, Moved, Movement, Payloads, Place, Pose, Scripts, Section, Shared, Slot, Switch,
        TextureParameter, Unprep,
    };
}

/// A game's shader libraries, and what a shader binds.
pub mod shaders {
    pub use crate::shared::Shaders;
    pub use urtext_shaders::{texture_binds, ShaderCode, ShaderLibrary, TextureBind};
}

/// How the engine names a package, compares two names and spells an enumeration's value.
pub mod names {
    pub use urtext_names::{enumerated, folded, game_parts, game_path, game_spelling, one_name};
}

#[cfg(test)]
mod tests;

#[cfg(doctest)]
#[doc = include_str!("../../../../README.md")]
struct Readme;
