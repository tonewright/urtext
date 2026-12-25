// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::{Packing, W};

/// A shader library holding `shaders` (their bytes and stage byte) and `maps` (each a hash and the shaders it holds, by
/// their place in `shaders`), the code after a header of the layout Unreal writes, each shader a block of LZ4.
pub fn library(maps: &[([u8; 20], Vec<u32>)], shaders: &[(Vec<u8>, u8)]) -> Vec<u8> {
    let (mut code, mut entries) = (W::default(), W::default());
    for (bytes, stage) in shaders {
        let packed = Packing::Lz4.pack(bytes);
        entries.u64(code.at()).u32(packed.len() as u32).u32(bytes.len() as u32).u8(*stage);
        code.0.extend(&packed);
    }
    let (mut hashes, mut spans, mut indices) = (W::default(), W::default(), W::default());
    for (hash, held) in maps {
        hashes.0.extend(hash);
        spans.u32(indices.at() as u32 / 4).u32(held.len() as u32).u32(0).u32(0);
        for shader in held {
            indices.u32(*shader);
        }
    }
    let mut out = W::default();
    out.u32(2).u32(maps.len() as u32).0.extend(&hashes.0);
    out.u32(shaders.len() as u32);
    (0..shaders.len()).for_each(|n| {
        out.0.extend([n as u8; 20]);
    });
    out.u32(maps.len() as u32).0.extend(&spans.0);
    out.u32(shaders.len() as u32).0.extend(&entries.0);
    out.u32(0);
    out.u32(indices.0.len() as u32 / 4).0.extend(&indices.0);
    out.0.extend(&code.0);
    out.0
}
