// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

/// The kind of data a chunk holds. Unreal 4 and Unreal 5 number the kinds differently.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ChunkKind {
    /// A package: its header, then its objects.
    Package,
    /// A package's bulk data, a `.ubulk` file.
    Bulk,
    /// Bulk data that a game may leave out, a `.uptnl` file.
    OptionalBulk,
    /// Bulk data that the engine maps into memory, a `.m.ubulk` file.
    MappedBulk,
    /// The engine's own classes and objects, by their hashes, in Unreal 5.
    ScriptObjects,
    /// The engine's own classes and objects, by their hashes, in Unreal 4.
    InitialLoad,
    /// The names that all packages share, in Unreal 4.
    Names,
    /// The hashes of the names in [`ChunkKind::Names`].
    NameHashes,
    /// The container's header: the packages it holds, and which packages each of them imports from.
    Header,
    /// A shader library's list of its shaders.
    ShaderLibrary,
    /// The code of a group of shaders.
    Shaders,
    /// Any other kind, by its number in the container.
    Other(u8),
}

const SHARED: [ChunkKind; 4] = [ChunkKind::Package, ChunkKind::Bulk, ChunkKind::OptionalBulk, ChunkKind::MappedBulk];

impl ChunkKind {
    /// Returns the kind that a container means by `number`. `renumbered` selects Unreal 5's numbering over Unreal 4's.
    pub fn told(number: u8, renumbered: bool) -> ChunkKind {
        let first = if renumbered { 1 } else { 2 };
        if let Some(&kind) = number.checked_sub(first).and_then(|n| SHARED.get(n as usize)) {
            return kind;
        }
        match (renumbered, number) {
            (true, 5) => ChunkKind::ScriptObjects,
            (true, 6) => ChunkKind::Header,
            (true, 8) => ChunkKind::ShaderLibrary,
            (true, 9) => ChunkKind::Shaders,
            (false, 7) => ChunkKind::InitialLoad,
            (false, 8) => ChunkKind::Names,
            (false, 9) => ChunkKind::NameHashes,
            (false, 10) => ChunkKind::Header,
            (false, 11) => ChunkKind::ShaderLibrary,
            (false, 12) => ChunkKind::Shaders,
            _ => ChunkKind::Other(number),
        }
    }

    /// Returns this kind's number, with `renumbered` as in [`ChunkKind::told`]. Returns `None` if the numbering lacks
    /// it.
    pub fn number(self, renumbered: bool) -> Option<u8> {
        match self {
            ChunkKind::Other(number) => Some(number),
            _ => (0..=12).find(|&number| ChunkKind::told(number, renumbered) == self),
        }
    }
}

/// The id of a chunk: 11 bytes and a kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ChunkId {
    /// The 11 bytes: a package's or container's number and an index, or part of a hash.
    pub name: [u8; 11],
    /// The kind of data in the chunk.
    pub kind: ChunkKind,
}

impl ChunkId {
    /// Creates the id of a chunk of a package or container `number`. `index` tells apart its chunks of the same kind.
    pub fn new(number: u64, index: u16, kind: ChunkKind) -> ChunkId {
        let mut name = [0; 11];
        name[..8].copy_from_slice(&number.to_le_bytes());
        name[8..10].copy_from_slice(&index.to_be_bytes());
        ChunkId { name, kind }
    }

    /// The number of the package or container the chunk belongs to. Meaningless if the chunk is named by a hash.
    pub fn number(&self) -> u64 {
        u64::from_le_bytes(*self.name.first_chunk().expect("eight bytes of eleven"))
    }
}
