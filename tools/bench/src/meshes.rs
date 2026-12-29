// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use urtext_unreal::assets::{Buffers, Influence, Lod, Section};
use urtext_unreal::{Game, OnDisk, Refused, SkeletalMesh, StaticMesh, Worker};

pub const MESHES: &[&str] = &["SkeletalMesh", "StaticMesh"];

/// A level of detail with every vertex decoded into numbers, as CUE4Parse loads it.
pub struct Vertices {
    positions: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    indices: Vec<u32>,
}

impl Vertices {
    fn of(lod: &Lod, buffers: &Buffers) -> Self {
        let count = buffers.vertex_count();
        let vertices = || 0..count;
        // Made because CUE4Parse makes them too. The digest leaves them out, as the two keep them in different forms.
        let tangents: Vec<([f32; 3], [f32; 4])> = vertices().filter_map(|n| Some((buffers.tangent(n)?, buffers.normal(n)?))).collect();
        let within = |section: &Section| section.base_vertex..section.base_vertex.saturating_add(section.vertices);
        let influences: Vec<Influence> = lod.sections.iter().flat_map(|section| within(section).flat_map(move |n| buffers.influences(section, n))).collect();
        std::hint::black_box((tangents, influences));
        Vertices {
            positions: vertices().filter_map(|n| buffers.position(n)).collect(),
            uvs: vertices().flat_map(|n| (0..buffers.uv_channels()).filter_map(move |channel| buffers.uv(n, channel))).collect(),
            indices: match buffers.index_size() {
                2 => buffers.indices().as_chunks().0.iter().map(|&two| u16::from_le_bytes(two).into()).collect(),
                _ => buffers.indices().as_chunks().0.iter().map(|&four| u32::from_le_bytes(four)).collect(),
            },
        }
    }

    pub fn size(&self) -> u64 {
        (size_of_val(&self.positions[..]) + size_of_val(&self.uvs[..]) + size_of_val(&self.indices[..])) as u64
    }

    pub fn digest(&self) -> u32 {
        let mut whole = crc32fast::Hasher::new();
        self.positions.as_flattened().iter().chain(self.uvs.as_flattened()).for_each(|number| whole.update(&number.to_le_bytes()));
        self.indices.iter().for_each(|index| whole.update(&index.to_le_bytes()));
        whole.finalize()
    }
}

pub fn mesh(game: &Game<OnDisk>, worker: &mut Worker, path: &str, mut level: impl FnMut(&Vertices)) -> Result<bool, Refused> {
    let Some(opened) = game.package(path, worker)? else { return Ok(false) };
    if opened.header().exported(MESHES).is_none() {
        return Ok(false);
    }
    let mut loaded = opened.load()?;
    let lods = match loaded.package.find(SkeletalMesh::read)? {
        Some(mesh) => mesh.lods,
        None => match loaded.package.find(StaticMesh::read)? {
            Some(mesh) => mesh.lods,
            None => return Ok(false),
        },
    };
    for lod in &lods {
        if let Ok(Some(buffers)) = loaded.streams.buffers(lod) {
            level(&std::hint::black_box(Vertices::of(lod, &buffers)));
        }
    }
    Ok(true)
}
