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
use urtext_cursor::{Cursor, Ranges, Refused};
use urtext_ids::ChunkId;

/// What a shader library lists: which shaders each shader map holds, and where each shader's code lies.
///
/// It is read from a file of its own (`ShaderArchive-*.ushaderbytecode`), whose code follows the list, or from an IoStore
/// container of Unreal 5, which keeps the code apart from it, a chunk for each group of shaders. Either way the code of one
/// shader is found without reading the rest.
pub struct ShaderLibrary {
    listed: Listed,
    codes: Codes,
}

impl fmt::Debug for ShaderLibrary {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ShaderLibrary").finish_non_exhaustive()
    }
}

/// What a [`ShaderLibrary`]'s code is read from: the library itself, by range, and the chunks of the container it came in.
pub trait ShaderCode: Ranges {
    /// The code of a group of shaders, the chunk `id`, into `out`; refused where the library is no container's.
    fn group(&mut self, id: &ChunkId, out: &mut Vec<u8>) -> Result<(), Refused>;
}

impl ShaderCode for &[u8] {
    fn group(&mut self, _: &ChunkId, _: &mut Vec<u8>) -> Result<(), Refused> {
        Err(Refused::unsupported("a group of shaders, which its container alone holds"))
    }
}

// What either form of a library lists alike: the hashes of its maps, and each map's shaders, as so many
// numbers from a place in `indices`.
struct Listed {
    hashes: Hashes,
    spans: Vec<(u32, u32)>,
    indices: Vec<u32>,
}

// Where each shader's code lies, by which form it is.
enum Codes {
    Filed(Filed),
    Grouped(Grouped),
}

impl ShaderLibrary {
    /// The library `file` holds, its list read whole.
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
            return Err(Refused::Layout("a shader map's shaders"));
        }
        Ok(ShaderLibrary { listed, codes })
    }

    /// How many shader maps it lists.
    pub fn maps(&self) -> usize {
        self.listed.spans.len()
    }

    /// The hash that names map `map`: twenty bytes, or eight from Unreal 5.8 on. Panics past [`ShaderLibrary::maps`].
    pub fn hash(&self, map: usize) -> &[u8] {
        self.listed.hashes.get(map)
    }

    /// The map `hash` names; none where it is not of this library's length.
    pub fn map(&self, hash: &[u8]) -> Option<usize> {
        self.listed.hashes.find(hash)
    }

    /// Each map whose hash lies in `bytes`, once and in order of first sight: the maps a material's cooked bytes keep.
    pub fn maps_in(&self, bytes: &[u8]) -> Vec<usize> {
        self.maps_at(bytes).into_iter().map(|(map, _)| map).collect()
    }

    /// [`ShaderLibrary::maps_in`], each map with where its hash first lies in `bytes`.
    pub fn maps_at(&self, bytes: &[u8]) -> Vec<(usize, usize)> {
        let mut met = HashSet::new();
        self.listed.hashes.in_bytes(bytes).filter(|&(map, _)| met.insert(map)).collect()
    }

    /// The shaders map `map` holds, by their number in the library. Panics past [`ShaderLibrary::maps`].
    pub fn shaders(&self, map: usize) -> &[u32] {
        let (first, count) = self.listed.spans[map];
        &self.listed.indices[first as usize..][..count as usize]
    }

    /// The stage byte the library gives `shader`, one of a map's, as the engine numbers its stages.
    pub fn stage(&self, shader: u32) -> u8 {
        match &self.codes {
            Codes::Filed(codes) => codes.stage(shader),
            Codes::Grouped(codes) => codes.stage(shader),
        }
    }

    /// `shaders` in the order their code lies in, one of the same place by its number.
    pub fn order(&self, shaders: &mut [u32]) {
        match &self.codes {
            Codes::Filed(codes) => shaders.sort_unstable_by_key(|&shader| (codes.place(shader), shader)),
            Codes::Grouped(codes) => shaders.sort_unstable_by_key(|&shader| (codes.place(shader), shader)),
        }
    }

    /// Each of `shaders` once, decoded, in the order their code lies in: `code` is what the library
    /// was read from. Ask for all that are wanted at once: a file's that lie near each other are read together, and a
    /// container's group, most often of many maps, is read and decoded whole for each call that wants one of its shaders.
    pub fn fetch(&self, code: &mut dyn ShaderCode, shaders: &[u32], each: &mut dyn FnMut(u32, &[u8])) -> Result<(), Refused> {
        if shaders.iter().any(|&shader| shader as usize >= self.codes.len()) {
            return Err(Refused::Layout("a shader's number"));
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
}

// The `count` numbers of `indices` from `first`.
fn held(indices: &[u32], first: u32, count: u32) -> Option<&[u32]> {
    indices.get(first as usize..)?.get(..count as usize)
}
