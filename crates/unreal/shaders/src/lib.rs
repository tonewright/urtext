// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Unreal Engine's shader libraries read without the engine, a file's and a container's: which shaders each shader map holds
//! and each shader's code; and what a shader of Unreal 4 binds.

#![warn(missing_debug_implementations)]

mod binds;
mod library;

pub use binds::{texture_binds, TextureBind};
pub use library::{ShaderCode, ShaderLibrary};
pub use urtext_cursor::{Ranges, Refused};
pub use urtext_ids::{ChunkId, ChunkKind};

#[cfg(test)]
mod tests;
