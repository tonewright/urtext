// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::W;

/// `data` as an LZ4 block of one run of literals, which every decoder reads.
pub fn lz4_literals(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut rest = data.len();
    out.push((rest.min(15) as u8) << 4);
    if rest >= 15 {
        rest -= 15;
        while rest >= 255 {
            out.push(255);
            rest -= 255;
        }
        out.push(rest as u8);
    }
    out.extend(data);
    out
}

/// A shader library holding `shaders` (their bytes and stage byte) and `maps` (each a hash and the shaders it holds, by
/// their place in `shaders`), the code after a header of the layout Unreal writes, each shader one run of literals.
pub fn library(maps: &[([u8; 20], Vec<u32>)], shaders: &[(Vec<u8>, u8)]) -> Vec<u8> {
    let (mut code, mut entries) = (W::default(), W::default());
    for (bytes, stage) in shaders {
        let packed = lz4_literals(bytes);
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
