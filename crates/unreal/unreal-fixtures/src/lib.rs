// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Unreal files made in memory for tests: a pak or an IoStore container of any version, its files packed by any codec and
//! encrypted whole or in part, a package of Unreal 5 as either keeps it, and a package exporting a texture, an Oodle storage provider, a skeletal or static mesh, a morph target, a material instance and the
//! shader maps it keeps inline, an animation notify, a data table or imports alone, and a shader library, laid out as
//! `urtext-pak`, `urtext-iostore` and `urtext-packages` read them, with each departure from the engine they know.

mod animation;
mod bundle;
mod container;
mod filed;
mod five;
mod library;
mod mappings;
mod nameless;
mod master;
mod material;
mod mesh;
mod moved;
mod package;
mod packing;
mod pak;
mod still;
mod table;
mod tagged;

pub use animation::Animation;
pub use bundle::{scripts, Bundle, Engine, Held, Payload, Shown};
pub use container::{container, listing, Cooked, Shelving};
pub use filed::Filed;
pub use library::{library, Shelved};
pub use five::{five_mappings, five_texture, FiveBuffers, FiveCooked, FiveMesh, FiveMorph, FiveSkin, FIVE_NAMES};
pub use moved::FiveMoved;
pub use nameless::{complete, nameless};
pub use mappings::{Slot, Typed, Usmap};
pub use master::Master;
pub use material::{inline_maps, FrozenMap, Material, Named};
pub use mesh::{morph_target, morph_target_moving, morph_target_of, skeletal_mesh, skeletal_mesh_holding, skeletal_mesh_listing, FixtureLod, FixtureSection};
pub use package::{bulk, formatted, header_len, name, named, numbered, object, package, package_of, texture, without_longer_sections, Bulk, Export, Import, BULK_START, CLASSES, IMPORTS, LONGER_SECTIONS, MATERIAL, NAMES};
pub use packing::Packing;
pub use pak::{pak, pak_as, pak_deleting, Built, File, Layout, KEY, OTHER};
pub use table::{data_table, importing};
pub use still::{StillBuffers, StillMesh, STILL_DEPARTS};
pub use tagged::Tagged;

/// `key` as the 64 hex digits a person pastes.
pub fn hex(key: &[u8; 32]) -> String {
    key.iter().map(|b| format!("{b:02x}")).collect()
}

/// Little-endian bytes written in order.
#[derive(Default)]
pub struct W(pub Vec<u8>);

impl W {
    /// Writes `v`.
    pub fn u8(&mut self, v: u8) -> &mut Self {
        self.0.push(v);
        self
    }

    /// Writes `v`.
    pub fn u32(&mut self, v: u32) -> &mut Self {
        self.0.extend(v.to_le_bytes());
        self
    }

    /// Writes `v`.
    pub fn u16(&mut self, v: u16) -> &mut Self {
        self.0.extend(v.to_le_bytes());
        self
    }

    /// Writes `v`.
    pub fn f32(&mut self, v: f32) -> &mut Self {
        self.0.extend(v.to_le_bytes());
        self
    }

    /// Writes `v`.
    pub fn i32(&mut self, v: i32) -> &mut Self {
        self.0.extend(v.to_le_bytes());
        self
    }

    /// Writes `v`.
    pub fn u64(&mut self, v: u64) -> &mut Self {
        self.0.extend(v.to_le_bytes());
        self
    }

    /// Writes `n` zeros.
    pub fn zeros(&mut self, n: usize) -> &mut Self {
        self.0.resize(self.0.len() + n, 0);
        self
    }

    /// Writes `text` as an engine string: its length with its end, its bytes, a zero.
    pub fn fstring(&mut self, text: &str) -> &mut Self {
        self.i32(text.len() as i32 + 1);
        self.0.extend(text.as_bytes());
        self.u8(0)
    }

    /// Where the next byte is written: how many are written.
    pub fn at(&self) -> u64 {
        self.0.len() as u64
    }
}

/// The two files of a package under `folder`, a `/` ending it, whose export is the texture `T_Skin` of one 64 by 64
/// level, `top`.
pub fn texture_files(folder: &str, top: Vec<u8>) -> Vec<File> {
    let data = texture(true, None, &[(64, Bulk::Inline(top))], false, header_len(1));
    let (uasset, uexp) = package(&[Export { class: -1, outer: 0, name: "T_Skin", flags: 0, data }], 1, 522, None);
    let at = |kind: &str| -> &'static str { Box::leak(format!("{folder}T_Skin.{kind}").into_boxed_str()) };
    [("uasset", uasset), ("uexp", uexp)].into_iter().map(|(kind, data)| File { path: at(kind), data, compressed: true, encrypted: None }).collect()
}

#[cfg(test)]
mod tests {
    use urtext_packages::{Departures, Header, Package, Texture};

    #[test]
    fn a_texture_package_reads_back_as_one_texture_of_one_level_under_its_folder() {
        let files = super::texture_files("Client/Content/Fx/", vec![9; 4096]);
        assert_eq!(files.iter().map(|file| file.path).collect::<Vec<_>>(), ["Client/Content/Fx/T_Skin.uasset", "Client/Content/Fx/T_Skin.uexp"]);
        let departures = Departures { offsets_from_here: true, ..Departures::default() };
        let package = Package::new(Header::read(&files[0].data, &departures).expect("reads"), &files[1].data);
        let texture = package.find(Texture::read).expect("reads").expect("a texture");
        assert_eq!(texture.levels.iter().map(|level| level.width).collect::<Vec<_>>(), [64]);
    }
}
