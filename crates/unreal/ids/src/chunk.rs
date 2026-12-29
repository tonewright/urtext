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

/// How a container numbers the kinds of its chunks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Numbering {
    /// As Unreal 4 does.
    Four,
    /// As Unreal 5 does.
    Five,
}

const SHARED: [ChunkKind; 4] = [ChunkKind::Package, ChunkKind::Bulk, ChunkKind::OptionalBulk, ChunkKind::MappedBulk];

impl ChunkKind {
    /// Returns the kind that a container means by `number`.
    pub fn told(number: u8, numbering: Numbering) -> ChunkKind {
        let first = match numbering {
            Numbering::Four => 2,
            Numbering::Five => 1,
        };
        if let Some(&kind) = number.checked_sub(first).and_then(|n| SHARED.get(n as usize)) {
            return kind;
        }
        match (numbering, number) {
            (Numbering::Five, 5) => ChunkKind::ScriptObjects,
            (Numbering::Five, 6) => ChunkKind::Header,
            (Numbering::Five, 8) => ChunkKind::ShaderLibrary,
            (Numbering::Five, 9) => ChunkKind::Shaders,
            (Numbering::Four, 7) => ChunkKind::InitialLoad,
            (Numbering::Four, 8) => ChunkKind::Names,
            (Numbering::Four, 9) => ChunkKind::NameHashes,
            (Numbering::Four, 10) => ChunkKind::Header,
            (Numbering::Four, 11) => ChunkKind::ShaderLibrary,
            (Numbering::Four, 12) => ChunkKind::Shaders,
            _ => ChunkKind::Other(number),
        }
    }

    /// Returns this kind's number, or `None` if the numbering lacks it.
    pub fn number(self, numbering: Numbering) -> Option<u8> {
        match self {
            ChunkKind::Other(number) => Some(number),
            _ => (0..=12).find(|&number| ChunkKind::told(number, numbering) == self),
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
