// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reads Unreal Engine's shader libraries without the engine, from a file or an IoStore container: the shaders that
//! each shader map holds, and the code of each shader. For shaders of Unreal 4 it also reads which textures they bind.

#![warn(missing_debug_implementations)]

mod binds;
mod library;

pub use binds::{texture_binds, TextureBind};
pub use library::{ShaderCode, ShaderLibrary};
pub use urtext_cursor::{Ranges, Refused};
pub use urtext_ids::{ChunkId, ChunkKind};

#[cfg(test)]
mod tests;
