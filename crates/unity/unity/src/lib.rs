// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reads the files of games made with Unity, without the engine. This is the crate a tool depends on; the other
//! `urtext-*` crates are its parts.
//!
//! To find and read the objects of a whole game:
//!
//! 1. [`Indexer::page`] reads a [`Page`] from each file of the game: which archives and files it holds, and the assets in
//!    them that are [`Wanted`]. Share the indexer between as many threads as you like, each with a [`Worker`]. If the game
//!    scrambled its archives, you supply its [`ScrambleTables`].
//! 2. [`Indexer::game`] makes a [`Game`] of the pages. Its [`Catalogue`] lists the assets.
//! 3. [`Game::open`] opens the file that holds an asset, and [`Game::load`] reads the asset. [`Game::follow`] finds the object
//!    that a [`Reference`] refers to, and [`Game::stream`] reads the large data that an object keeps in a file of its own.
//! 4. [`Mesh::read`], [`Texture::read`], [`AnimationClip::read`], [`Material::read`], [`Shader::read`],
//!    [`SkinnedRenderer::read`], [`Transform::read`] and [`GameObject::read`] each read an object of their class from its [fields](Loaded::fields).
//!    [`Game::fetch`] reads the bytes of a mesh's vertices, a texture's pixels or an animation's samples, which
//!    [`Mesh::vertices`], [`Texture::pixels`] and [`AnimationClip::clip`] take. [`Game::skeleton`] reads the bones of a
//!    renderer, and an [`animation::Player`] poses them.
//! 5. Save [`Page::bytes`] of each file and [`Trees::bytes`]. The next time, only files that changed are read again. Every
//!    file is, if the trees are lost.
//!
//! To read one file alone:
//!
//! 1. [`archives`](files::archives) opens the archives in it, and lists what each holds. [`Entry::open`](files::Entry::open) reads a file in one.
//! 2. [`SerializedFile::read`](files::SerializedFile::read) reads what a file holds: its [objects](files::Object), by number.
//! 3. [`SerializedFile::tree`](files::SerializedFile::tree) returns the [`Tree`] that says how objects of one [`Kind`] are stored. Many files lack
//!    their trees, and [`Trees`] keeps those of the others.
//! 4. [`Ranges::range`](files::Ranges::range) reads an object's bytes from the file, at [`Object::at`](files::Object::at). [`Tree::object`] checks them, and each
//!    [`Value`] in it is read when it is asked for.
//!
//! Whatever cannot be read fails with [`Refused`], which says why. Nothing is guessed. If no file of a game says how
//! objects of a class are stored, they fail with [`Refused::NoLayoutOf`], and you can [supply](Trees::supply) the layout.

#![warn(missing_debug_implementations)]

pub mod files;
mod game;
mod index;
mod indexer;
mod joints;
mod opened;
mod worker;

pub use game::{Game, Loaded, Target};
pub use index::{Asset, Catalogue, FileId, Page, Wanted};
pub use indexer::Indexer;
pub use joints::Rig;
pub use opened::Opened;
pub use read_at::{Handles, OnDisk, ReadAt};
pub use urtext_assets::{AnimationClip, AssetBundle, GameObject, Material, Mesh, Shader, Skeleton, SkinnedRenderer, Texture, Transform};
pub use urtext_cursor::Refused;
pub use urtext_scrambled::{NotTables, ScrambleTables};
pub use urtext_trees::{Array, Fields, Hash128, Items, Kind, NotLayouts, Reference, Struct, Supplied, Tree, Trees, Value};
pub use worker::Worker;

/// The parts of an [`AnimationClip`], and what plays them.
pub mod animation {
    pub use urtext_assets::{At, Clip, EulerOrder, Event, Moves, Player, Property, Track};
}

/// The parts of a [`Mesh`], a [`Skeleton`], a [`Texture`] and a [`Material`].
pub mod assets {
    pub use urtext_assets::{Attribute, Channel, Data, Frame, Influence, Joint, Level, Moved, NumberFormat, PixelFormat, Pixels, Pose, Section, Shape, Stream, TextureProperty, Topology, Vertices};
}

#[cfg(test)]
mod tests;

#[cfg(doctest)]
#[doc = include_str!("../../../../docs/LIBRARY.md")]
struct Library;
