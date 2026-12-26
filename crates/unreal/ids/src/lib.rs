// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What an IoStore container tells packages, their objects and its chunks by.

#![warn(missing_debug_implementations)]

mod chunk;

pub use chunk::{ChunkId, ChunkKind};

/// The number a container knows a package by: [`hashed`] of the path the game names it by.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PackageId(pub u64);

impl PackageId {
    /// The package at `path` (`/Game/…/T_Hair_D`).
    pub fn of(path: &str) -> PackageId {
        PackageId(hashed(path))
    }
}

/// The hash the engine tells a package by, and an object another package imports: of `text`'s UTF-16, its case folded.
pub fn hashed(text: &str) -> u64 {
    let units: Vec<u8> = text.encode_utf16().flat_map(|unit| if unit < 128 { u16::from((unit as u8).to_ascii_lowercase()) } else { unit }.to_le_bytes()).collect();
    cityhasher::hash(units)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_package_is_numbered_by_its_path_whatever_its_case() {
        assert_eq!(["/Script/CoreUObject", "/script/coreuobject"].map(PackageId::of), [PackageId(0x21fe_bf02_cdde_2af3); 2]);
        assert_ne!(hashed("/Game/É"), hashed("/Game/é"), "ASCII alone is folded");
    }
}
