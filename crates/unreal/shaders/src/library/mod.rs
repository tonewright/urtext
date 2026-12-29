// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

mod arrays;
mod filed;
mod grouped;
mod hashes;
mod unpacked;

use std::fmt;
use std::collections::HashSet;

use filed::Filed;
use grouped::Grouped;
use hashes::Hashes;
use read_at::ReadAt;
use urtext_cursor::{Cursor, Ranges, Refused};
use urtext_ids::ChunkId;

/// The list of a shader library: the shaders each shader map holds, and the place of each shader's code.
///
/// A library in a pak is one file (`ShaderArchive-*.ushaderbytecode`), with the code after the list. An Unreal 5
/// container keeps the code apart from the list, in one chunk for each group of shaders. [`ShaderLibrary::fetch`] reads
/// the code of single shaders from either.
pub struct ShaderLibrary {
    listed: Listed,
    codes: Codes,
}

impl fmt::Debug for ShaderLibrary {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ShaderLibrary").finish_non_exhaustive()
    }
}

/// What a [`ShaderLibrary`] is read from: its file, by range, and the chunks of the container it came from.
pub trait ShaderCode: Ranges {
    /// Reads the chunk `id`, the code of a group of shaders, into `out`. Fails if the library is not a container's.
    fn group(&mut self, id: &ChunkId, out: &mut Vec<u8>) -> Result<(), Refused>;
}

/// A library that is a file of its own, on disk or in memory.
impl<S: ReadAt + ?Sized> ShaderCode for &S {
    fn group(&mut self, _: &ChunkId, _: &mut Vec<u8>) -> Result<(), Refused> {
        Err(Refused::Missing("the container of a group of shaders".into()))
    }
}

// What both forms of library list. A map's span is the first of its shaders in `indices` and their count.
struct Listed {
    hashes: Hashes,
    spans: Vec<(u32, u32)>,
    indices: Vec<u32>,
}

enum Codes {
    Filed(Filed),
    Grouped(Grouped),
}

impl ShaderLibrary {
    /// Reads the list of the library in `file`, not its code. Fails with [`Refused::Magic`] for an unknown version.
    pub fn read(file: &mut dyn Ranges) -> Result<ShaderLibrary, Refused> {
        let mut version = Vec::new();
        file.range(0, 4, &mut version)?;
        let (listed, codes) = match Cursor::new(&version).u32()? {
            grouped::VERSION => grouped::read(file).map(|(listed, codes)| (listed, Codes::Grouped(codes)))?,
            filed::VERSION => filed::read(file).map(|(listed, codes)| (listed, Codes::Filed(codes)))?,
            _ => return Err(Refused::Magic),
        };
        let Listed { spans, indices, .. } = &listed;
        if indices.iter().any(|&shader| shader as usize >= codes.len()) || spans.iter().any(|&(first, count)| held(indices, first, count).is_none()) {
            return Err(Refused::Malformed("a shader map's shaders"));
        }
        Ok(ShaderLibrary { listed, codes })
    }

    /// The number of shader maps.
    pub fn maps(&self) -> usize {
        self.listed.spans.len()
    }

    /// Returns the hash that names `map`: 20 bytes, or 8 from Unreal 5.8 on. Panics if there is no such map.
    pub fn hash(&self, map: usize) -> &[u8] {
        self.listed.hashes.get(map)
    }

    /// Returns the shader map that `hash` names. Returns `None` for a hash the library lacks or of another length.
    pub fn map(&self, hash: &[u8]) -> Option<usize> {
        self.listed.hashes.find(hash)
    }

    /// Returns the shader maps whose hash occurs in `bytes`, once each and in the order they occur. A material's cooked
    /// bytes hold the hashes of its maps.
    pub fn maps_in(&self, bytes: &[u8]) -> Vec<usize> {
        self.maps_at(bytes).into_iter().map(|(map, _)| map).collect()
    }

    /// Returns the same maps as [`ShaderLibrary::maps_in`], each with the offset in `bytes` where its hash first
    /// occurs.
    pub fn maps_at(&self, bytes: &[u8]) -> Vec<(usize, usize)> {
        let mut met = HashSet::new();
        self.listed.hashes.in_bytes(bytes).filter(|&(map, _)| met.insert(map)).collect()
    }

    /// Returns the shaders that `map` holds, as numbers in the library. Panics if there is no such map.
    pub fn shaders(&self, map: usize) -> &[u32] {
        let (first, count) = self.listed.spans[map];
        &self.listed.indices[first as usize..][..count as usize]
    }

    /// Returns the stage of `shader`, as the engine numbers stages. Panics if there is no such shader.
    pub fn stage(&self, shader: u32) -> u8 {
        match &self.codes {
            Codes::Filed(codes) => codes.stage(shader),
            Codes::Grouped(codes) => codes.stage(shader),
        }
    }

    /// Sorts `shaders` in the order their code lies. Panics if there is no such shader.
    pub fn order(&self, shaders: &mut [u32]) {
        shaders.sort_unstable_by_key(|&shader| (self.codes.place(shader), shader));
    }

    /// Decodes `shaders` and calls `each` once with every shader's number and code, in the order the code lies. `code`
    /// is what the library was read from.
    ///
    /// Ask for all the shaders you need in one call. Those near each other in a file are read together, and a
    /// container's group is decoded whole in every call that needs any of its shaders.
    pub fn fetch(&self, code: &mut dyn ShaderCode, shaders: &[u32], each: &mut dyn FnMut(u32, &[u8])) -> Result<(), Refused> {
        if shaders.iter().any(|&shader| shader as usize >= self.codes.len()) {
            return Err(Refused::Malformed("a shader's number"));
        }
        let mut order: Vec<u32> = shaders.to_vec();
        self.order(&mut order);
        order.dedup();
        match &self.codes {
            Codes::Filed(codes) => codes.fetch(code, &order, each),
            Codes::Grouped(codes) => codes.fetch(code, &order, each),
        }
    }
}

impl Codes {
    fn len(&self) -> usize {
        match self {
            Codes::Filed(codes) => codes.len(),
            Codes::Grouped(codes) => codes.len(),
        }
    }

    fn place(&self, shader: u32) -> u64 {
        match self {
            Codes::Filed(codes) => codes.place(shader),
            Codes::Grouped(codes) => codes.place(shader),
        }
    }
}

fn held(indices: &[u32], first: u32, count: u32) -> Option<&[u32]> {
    indices.get(first as usize..)?.get(..count as usize)
}
