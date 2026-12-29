// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Unity's assets, read from the fields that a type tree gives an object.
//!
//! An asset borrows what it can from the object's bytes. Its largest part, such as the vertices of a [`Mesh`] or the pixels of a [`Texture`], is its
//! [`Data`], which often lies in another file of the game.

#![warn(missing_debug_implementations)]

mod animation;
mod bundle;
mod channel;
mod data;
mod fields;
mod material;
mod mesh;
mod object;
mod pixel_format;
mod renderer;
mod shader;
mod shape;
mod skeleton;
mod texture;
mod transform;
mod vertices;

pub use animation::{AnimationClip, At, Clip, EulerOrder, Event, Moves, Player, Property, Track};
pub use bundle::AssetBundle;
pub use channel::{Channel, NumberFormat};
pub use data::Data;
pub use material::{Material, TextureProperty};
pub use mesh::{Mesh, Section, Topology};
pub use object::GameObject;
pub use pixel_format::PixelFormat;
pub use renderer::SkinnedRenderer;
pub use shader::Shader;
pub use shape::{Frame, Moved, Shape};
pub use skeleton::{Joint, Skeleton};
pub use texture::{Level, Pixels, Texture};
pub use transform::{Pose, Transform};
pub use vertices::{Attribute, Influence, Stream, Vertices};

#[cfg(test)]
mod tests;
