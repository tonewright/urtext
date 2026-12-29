// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Makes Unity's files in memory for tests: type trees, objects stored by them, serialized files, and archives of
//! files, as the engine writes them and as a game scrambles them.

#![warn(missing_debug_implementations)]

mod archive;
mod bundle;
mod clip;
mod model;
mod object;
mod out;
mod scrambled;
mod serialized;
mod tree;

pub use archive::Archive;
pub use bundle::bundle;
pub use clip::{clip_layout, MadeClip, MadeCurve, MadeFrame};
pub use model::{game_object, scene, shader, skinned_renderer, transform, MadeMaterial, MadeMesh, MadeTexture, MODEL};
pub use object::{object, OBJECT};
pub use scrambled::{scrambled, tables};
pub use serialized::{Serialized, Typed};
pub use tree::{tree, Node};
pub use urtext_fixtures::{clip, clip_apart, patterned, Packing, Recorded};
