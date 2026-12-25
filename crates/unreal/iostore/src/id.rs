// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

/// What a chunk holds, whichever number the engine's version gives it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Kind {
    /// A package: its header, and its objects after it.
    Package,
    /// A package's bulk data, a `.ubulk`.
    Bulk,
    /// Bulk data a game may leave out, a `.uptnl`.
    OptionalBulk,
    /// Bulk data the engine maps into memory, a `.m.ubulk`.
    MappedBulk,
    /// The engine's own objects by their hash, from Unreal 5 on.
    ScriptObjects,
    /// The engine's own objects by their hash, in Unreal 4.
    InitialLoad,
    /// The names every package shares, in Unreal 4.
    Names,
    /// The hashes of [`Kind::Names`].
    NameHashes,
    /// What packages a container holds, and what each needs.
    Header,
    /// A shader library's list of its shaders.
    ShaderLibrary,
    /// A group of shaders' code.
    Shaders,
    /// Another, by the number the container gives it.
    Other(u8),
}

const SHARED: [Kind; 4] = [Kind::Package, Kind::Bulk, Kind::OptionalBulk, Kind::MappedBulk];

impl Kind {
    pub(crate) fn told(number: u8, renumbered: bool) -> Kind {
        let first = if renumbered { 1 } else { 2 };
        if let Some(&kind) = number.checked_sub(first).and_then(|n| SHARED.get(n as usize)) {
            return kind;
        }
        match (renumbered, number) {
            (true, 5) => Kind::ScriptObjects,
            (true, 6) => Kind::Header,
            (true, 8) => Kind::ShaderLibrary,
            (true, 9) => Kind::Shaders,
            (false, 7) => Kind::InitialLoad,
            (false, 8) => Kind::Names,
            (false, 9) => Kind::NameHashes,
            (false, 10) => Kind::Header,
            (false, 11) => Kind::ShaderLibrary,
            (false, 12) => Kind::Shaders,
            _ => Kind::Other(number),
        }
    }

    pub(crate) fn number(self, renumbered: bool) -> Option<u8> {
        match self {
            Kind::Other(number) => Some(number),
            _ => (0..=12).find(|&number| Kind::told(number, renumbered) == self),
        }
    }
}

/// What names a chunk in every container: 11 bytes, and what it holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ChunkId {
    /// The bytes that tell it apart: a number and an index, or a part of a hash.
    pub name: [u8; 11],
    /// What it holds.
    pub kind: Kind,
}

impl ChunkId {
    /// The chunk of `kind` that belongs to package or container `number`, `index` telling apart those of one kind.
    pub fn new(number: u64, index: u16, kind: Kind) -> ChunkId {
        let mut name = [0; 11];
        name[..8].copy_from_slice(&number.to_le_bytes());
        name[8..10].copy_from_slice(&index.to_be_bytes());
        ChunkId { name, kind }
    }

    /// The number of the package or container it belongs to, where its name is not a hash.
    pub fn number(&self) -> u64 {
        u64::from_le_bytes(*self.name.first_chunk().expect("eight bytes of eleven"))
    }
}
