// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::{Packing, W};

/// Returns a shader library file, its code compressed with LZ4. Each of `maps` is a hash and the indices of its
/// shaders, and each of `shaders` is the code and the stage.
pub fn library(maps: &[([u8; 20], Vec<u32>)], shaders: &[(Vec<u8>, u8)]) -> Vec<u8> {
    Shelved { maps: maps.iter().map(|(hash, held)| (hash.to_vec(), held.clone())).collect(), shaders: shaders.to_vec(), packing: Some(Packing::Lz4) }.filed()
}

/// Returns what surrounds a shader's compiled code: its resource tables, of which `textures` is the last, and the
/// optional data that names its uniform buffers.
pub fn shader(textures: &[u32], buffers: &[&str]) -> (Vec<u8>, Vec<u8>) {
    let (mut head, mut tail, mut names) = (W::default(), W::default(), W::default());
    head.u32(0x11);
    for table in [&[0, 0, u32::MAX][..], &[2, 0, 0x100, u32::MAX], &[], &[0xaaaa_aaaa, 0xbbbb_bbbb], textures] {
        head.u32(table.len() as u32);
        table.iter().for_each(|&word| _ = head.u32(word));
    }
    names.u32(buffers.len() as u32);
    buffers.iter().for_each(|name| _ = names.fstring(name));
    tail.u8(b'p').u32(2).u8(7).u8(11).u8(b'u').u32(names.0.len() as u32).0.extend(names.0);
    let whole = tail.0.len() as u32 + 4;
    tail.u32(whole);
    (head.0, tail.0)
}

/// A chunk that holds a group of shaders: its 12-byte id and its bytes.
pub type Group = ([u8; 12], Vec<u8>);

/// A shader library, as a file or as the chunks of an Unreal 5 container.
#[derive(Clone)]
pub struct Shelved {
    /// The shader maps: the hash and the indices of the shaders of each. All hashes must have the same length.
    pub maps: Vec<(Vec<u8>, Vec<u32>)>,
    /// The shaders: the code and the stage of each.
    pub shaders: Vec<(Vec<u8>, u8)>,
    /// The codec of the code, or `None` for uncompressed code.
    pub packing: Option<Packing>,
}

impl Shelved {
    fn packed(&self, bytes: &[u8]) -> Vec<u8> {
        self.packing.map_or(bytes.to_vec(), |packing| packing.pack(bytes))
    }

    fn hashes(&self, w: &mut W) {
        w.u32(self.maps.len() as u32);
        self.maps.iter().for_each(|(hash, _)| w.0.extend(hash));
        let width = self.maps.first().map_or(20, |(hash, _)| hash.len());
        w.u32(self.shaders.len() as u32);
        (0..self.shaders.len()).for_each(|n| w.0.extend(vec![n as u8; width]));
    }

    /// Returns the library as one file: the lists, then the code.
    pub fn filed(&self) -> Vec<u8> {
        let (mut code, mut entries) = (W::default(), W::default());
        for (bytes, stage) in &self.shaders {
            let packed = self.packed(bytes);
            entries.u64(code.at()).u32(packed.len() as u32).u32(bytes.len() as u32).u8(*stage);
            code.0.extend(&packed);
        }
        let (mut spans, mut indices) = (W::default(), W::default());
        for (_, held) in &self.maps {
            spans.u32(indices.at() as u32 / 4).u32(held.len() as u32).u32(0).u32(0);
            held.iter().for_each(|&shader| _ = indices.u32(shader));
        }
        let mut out = W::default();
        out.u32(2);
        self.hashes(&mut out);
        out.u32(self.maps.len() as u32).0.extend(&spans.0);
        out.u32(self.shaders.len() as u32).0.extend(&entries.0);
        out.u32(0);
        out.u32(indices.0.len() as u32 / 4).0.extend(&indices.0);
        out.0.extend(&code.0);
        out.0
    }

    /// Returns the library as an Unreal 5 container keeps it: the chunk of its lists, and a chunk for each of `groups`,
    /// which holds these shaders.
    pub fn grouped(&self, groups: &[Vec<u32>]) -> (Vec<u8>, Vec<Group>) {
        let (mut spans, mut entries, mut indices) = (W::default(), W::default(), W::default());
        for (_, held) in &self.maps {
            spans.u32(indices.at() as u32 / 4).u32(held.len() as u32);
            held.iter().for_each(|&shader| _ = indices.u32(shader));
        }
        let (mut places, mut chunks) = (vec![0u64; self.shaders.len()], Vec::new());
        for (group, held) in groups.iter().enumerate() {
            let (first, mut whole) = (indices.at() as u32 / 4, Vec::new());
            for &shader in held {
                let (bytes, stage) = &self.shaders[shader as usize];
                places[shader as usize] = u64::from(*stage) | (group as u64) << 4 | (whole.len() as u64) << 34;
                whole.extend(bytes);
                indices.u32(shader);
            }
            let packed = self.packed(&whole);
            entries.u32(first).u32(held.len() as u32).u32(whole.len() as u32).u32(packed.len() as u32);
            let mut name = [group as u8 + 1; 12];
            name[11] = 9;
            chunks.push((name, packed));
        }
        let mut out = W::default();
        out.u32(1);
        self.hashes(&mut out);
        out.u32(chunks.len() as u32);
        chunks.iter().for_each(|(name, _)| out.0.extend(name));
        out.u32(self.maps.len() as u32).0.extend(&spans.0);
        out.u32(places.len() as u32);
        places.iter().for_each(|&place| _ = out.u64(place));
        out.u32(groups.len() as u32).0.extend(&entries.0);
        out.u32(indices.0.len() as u32 / 4).0.extend(&indices.0);
        (out.0, chunks)
    }
}
