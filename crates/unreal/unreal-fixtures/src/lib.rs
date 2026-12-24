// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Unreal files made in memory for tests: a pak of stored or Oodle-stored files, encrypted whole or in part, and a
//! package exporting a texture, an Oodle storage provider, a skeletal mesh, a morph target, a material instance and the
//! shader maps it keeps inline, an animation notify, a data table or imports alone, and a shader library, laid out as
//! `urtext-pak` and `urtext-packages` read them, with each departure from the engine they know.

mod animation;
mod library;
mod material;
mod mesh;
mod package;
mod table;
mod tagged;

pub use animation::Animation;
pub use library::{library, lz4_literals};
pub use material::{inline_maps, FrozenMap, Material, Named};
pub use mesh::{morph_target, morph_target_moving, morph_target_of, skeletal_mesh, skeletal_mesh_holding, skeletal_mesh_listing, FixtureLod, FixtureSection};
pub use package::{bulk, formatted, header_len, name, named, numbered, object, package, package_of, texture, without_longer_sections, Bulk, Export, Import, BULK_START, CLASSES, IMPORTS, LONGER_SECTIONS, MATERIAL, NAMES};
pub use table::{data_table, importing};
pub use tagged::Tagged;

use aes::cipher::{BlockCipherEncrypt, KeyInit};
use aes::Aes256;

/// The key a fixture pak is encrypted with.
pub const KEY: [u8; 32] = [7; 32];
/// A key that opens no fixture pak.
pub const OTHER: [u8; 32] = [9; 32];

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

/// `bytes` encrypted under `key`, a whole number of AES blocks.
pub fn encrypt(key: &[u8; 32], bytes: &mut [u8]) {
    let cipher = Aes256::new(key.into());
    for block in bytes.as_chunks_mut::<16>().0 {
        cipher.encrypt_block(block.into());
    }
}

/// `data` as Oodle blocks of `block` bytes each, stored rather than compressed.
pub fn stored(data: &[u8], block: usize) -> Vec<Vec<u8>> {
    data.chunks(block).map(|chunk| [&[0x4c, 0x06][..], chunk].concat()).collect()
}

/// A file a fixture pak holds.
pub struct File {
    /// Its path, under `Game/`.
    pub path: &'static str,
    /// Its bytes.
    pub data: Vec<u8>,
    /// Whether it is stored as Oodle blocks.
    pub compressed: bool,
    /// The byte of a reordered entry saying how much of it is encrypted (0 all, 1 2 MB, 2 2 KB, 4 none); none for a file not encrypted.
    pub encrypted: Option<u8>,
}

/// The two files of a package under `folder`, a `/` ending it, whose export is the texture `T_Skin` of one 64 by 64
/// level, `top`.
pub fn texture_files(folder: &str, top: Vec<u8>) -> Vec<File> {
    let data = texture(true, None, &[(64, Bulk::Inline(top))], false, header_len(1));
    let (uasset, uexp) = package(&[Export { class: -1, outer: 0, name: "T_Skin", flags: 0, data }], 1, 522, None);
    let at = |kind: &str| -> &'static str { Box::leak(format!("{folder}T_Skin.{kind}").into_boxed_str()) };
    [("uasset", uasset), ("uexp", uexp)].into_iter().map(|(kind, data)| File { path: at(kind), data, compressed: true, encrypted: None }).collect()
}

/// A fixture pak's bytes and where each file's data begins.
pub struct Built {
    /// The pak.
    pub bytes: Vec<u8>,
    /// Where each file's stored bytes begin, in the order given.
    pub data_at: Vec<u64>,
}

const BLOCK: usize = 0x1000;

/// A pak of version 11 or, its entries `reordered`, 12, holding `files` at their paths, a folder each, its indexes encrypted under `key` where given.
pub fn pak(files: &[File], reordered: bool, key: Option<&[u8; 32]>) -> Built {
    pak_deleting(files, &[], reordered, key)
}

/// [`pak`], its directory also holding a delete record at each of `deleted`, as a patch pak states a file it removes.
pub fn pak_deleting(files: &[File], deleted: &[&str], reordered: bool, key: Option<&[u8; 32]>) -> Built {
    let mut pak = W::default();
    let mut encoded = W::default();
    let mut places = Vec::new();
    let mut data_at = Vec::new();
    for file in files {
        let offset = pak.at();
        let encrypted = file.encrypted.is_some();
        let limit = match file.encrypted {
            Some(0) | None => u64::MAX,
            Some(1) => 0x20_0000,
            Some(2) => 0x800,
            Some(_) => 0,
        };
        let blocks = if file.compressed { stored(&file.data, BLOCK) } else { Vec::new() };
        pak.zeros(53 + if file.compressed { 4 + 16 * blocks.len() } else { 0 });
        data_at.push(pak.at());
        let mut left = limit;
        let mut runs: Vec<Vec<u8>> = if file.compressed { blocks.clone() } else { vec![file.data.clone()] };
        for run in &mut runs {
            let padded = run.len().next_multiple_of(16);
            if encrypted {
                let cut = match left > run.len() as u64 {
                    true => {
                        run.resize(padded, 0);
                        padded
                    }
                    false => left as usize,
                };
                encrypt(key.expect("a key for an encrypted file"), &mut run[..cut]);
                left = left.saturating_sub(padded as u64);
            }
            pak.0.extend(&run[..]);
            if encrypted {
                pak.zeros(padded - run.len());
            }
        }
        let compressed: u64 = blocks.iter().map(|b| b.len() as u64).sum();
        let count = if file.compressed { blocks.len() as u32 } else { 0 };
        let method = if file.compressed { 1u32 } else { 0 };
        let bits = 1 << 31 | 1 << 30 | 1 << 29 | (BLOCK as u32 >> 11) | count << 6 | (encrypted as u32) << 22 | method << 23;
        places.push(encoded.at() as i32);
        if reordered {
            let raw = (bits & 0x3f) << 16 | (bits >> 6) & 0xffff | (bits & 1 << 22) << 6 | ((bits >> 23) & 0x3f) << 22 | ((bits >> 29) & 3) << 30 | ((bits >> 31) & 1) << 29;
            encoded.u32(raw).u8(file.encrypted.unwrap_or(4)).u32(file.data.len() as u32).u32(offset as u32);
        } else {
            encoded.u32(bits).u32(offset as u32).u32(file.data.len() as u32);
        }
        if file.compressed {
            encoded.u32(compressed as u32);
            if count > 1 || encrypted {
                for block in &blocks {
                    encoded.u32(block.len() as u32);
                }
            }
        }
    }
    let mut directory = W::default();
    directory.i32((files.len() + deleted.len()) as i32);
    for (path, at) in files.iter().map(|file| file.path).zip(places).chain(deleted.iter().map(|path| (*path, i32::MIN))) {
        let (folder, name) = path.rsplit_once('/').expect("a path in a folder");
        directory.fstring(&format!("/{folder}/")).i32(1).fstring(name).i32(at);
    }
    let directory = sealed(directory.0, key);
    let directory_at = pak.at();
    pak.0.extend(&directory);
    let mut primary = W::default();
    primary.fstring("../../../").i32(files.len() as i32).u64(0).u32(0).u32(1).u64(directory_at).u64(directory.len() as u64).zeros(20);
    primary.i32(encoded.0.len() as i32).0.extend(&encoded.0);
    primary.i32(0);
    let primary = sealed(primary.0, key);
    let index_at = pak.at();
    pak.0.extend(&primary);
    pak.zeros(16).u8(key.is_some() as u8).u32(0x5a6f_12e1).u32(if reordered { 12 } else { 11 }).u64(index_at).u64(primary.len() as u64).zeros(20);
    let mut methods = [0u8; 160];
    methods[..5].copy_from_slice(b"Oodle");
    pak.0.extend(methods);
    Built { bytes: pak.0, data_at }
}

fn sealed(mut bytes: Vec<u8>, key: Option<&[u8; 32]>) -> Vec<u8> {
    if let Some(key) = key {
        bytes.resize(bytes.len().next_multiple_of(16), 0);
        encrypt(key, &mut bytes);
    }
    bytes
}

#[cfg(test)]
mod tests {
    use urtext_packages::{Departures, Package, Texture};

    #[test]
    fn a_texture_package_reads_back_as_one_texture_of_one_level_under_its_folder() {
        let files = super::texture_files("Client/Content/Fx/", vec![9; 4096]);
        assert_eq!(files.iter().map(|file| file.path).collect::<Vec<_>>(), ["Client/Content/Fx/T_Skin.uasset", "Client/Content/Fx/T_Skin.uexp"]);
        let departures = Departures { offsets_from_here: true, ..Departures::default() };
        let package = Package::read(&files[0].data, &departures).expect("reads");
        let texture = Texture::read(&package, &files[1].data).expect("reads").expect("a texture");
        assert_eq!(texture.levels.iter().map(|level| level.width).collect::<Vec<_>>(), [64]);
    }
}
