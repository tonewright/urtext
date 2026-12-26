// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Writes the first level of a skeletal or static mesh to an OBJ file, with a group for each section:
//! `cargo run --example mesh -- <folder of paks> /Game/Body/SK_Body body.obj`

mod folder;

use std::error::Error;
use std::fs::File;
use std::io::{BufWriter, Write};

use urtext_unreal::{SkeletalMesh, StaticMesh, Worker};

fn main() -> Result<(), Box<dyn Error>> {
    let [paks, name, to] = &std::env::args().skip(1).collect::<Vec<_>>()[..] else { return Err("give a folder of paks, a package and a file to write".into()) };
    let (game, mut worker) = (folder::open(paks)?, Worker::default());
    let mut loaded = game.package(name, &mut worker)?.ok_or("no such package")?.load()?;
    let (slots, lods) = match loaded.package.find(SkeletalMesh::read)? {
        Some(mesh) => (mesh.slots, mesh.lods),
        None => loaded.package.find(StaticMesh::read)?.map(|mesh| (mesh.slots, mesh.lods)).ok_or("it holds no mesh")?,
    };
    let first = lods.first().ok_or("it has no level")?;
    let buffers = loaded.streams.buffers(first)?.ok_or("its first level is not there")?;

    let mut out = BufWriter::new(File::create(to)?);
    for vertex in 0..buffers.vertex_count() {
        let ([x, y, z], [nx, ny, nz, _]) = (buffers.position(vertex).unwrap_or_default(), buffers.normal(vertex).unwrap_or_default());
        let [u, v] = buffers.uv(vertex, 0).unwrap_or_default();
        // The engine's space is left-handed with Z up, and OBJ's is right-handed with Y up. V runs down in the engine
        // and up in OBJ.
        writeln!(out, "v {x} {z} {y}\nvn {nx} {nz} {ny}\nvt {u} {}", 1.0 - v)?;
    }
    for (n, section) in first.sections.iter().enumerate() {
        let slot = slots.get(usize::from(section.slot));
        writeln!(out, "g section{n}\nusemtl {}", slot.map_or("default", |slot| &slot.name))?;
        let indices: Vec<u32> = buffers.section_indices(section).map(|index| index.saturating_add(1)).collect();
        if indices.iter().any(|&index| index > buffers.vertex_count()) {
            return Err("a triangle names a vertex it does not hold".into());
        }
        for &[a, b, c] in indices.as_chunks().0 {
            writeln!(out, "f {a}/{a}/{a} {b}/{b}/{b} {c}/{c}/{c}")?;
        }
    }
    out.flush()?;
    println!("{} vertices, {} sections in {to}", buffers.vertex_count(), first.sections.len());
    Ok(())
}
