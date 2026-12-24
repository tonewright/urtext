// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::{name, object, W, MATERIAL};

/// One section of a fixture mesh's level.
pub struct FixtureSection {
    /// Its material slot.
    pub slot: i16,
    /// Its first index.
    pub first: u32,
    /// Its triangles.
    pub triangles: u32,
    /// Its first vertex.
    pub base_vertex: u32,
    /// Its vertices.
    pub vertices: u32,
    /// The skeleton's bones it names.
    pub bones: Vec<u16>,
}

/// One level of a fixture mesh: its sections, kept inline or, where not, stated streamed apart.
pub struct FixtureLod {
    /// Its sections.
    pub sections: Vec<FixtureSection>,
    /// Whether its buffers lie inline.
    pub inline: bool,
}

/// A `USkeletalMesh` export's bytes: slots `MI_Hair`, drawn in the material of `/Game/Body/MI_Hair`, and `MI_Face`, in
/// none; a skeleton of `Root`, turned a quarter about x and scaled twice, `Head` 10 along z under it and turned a quarter
/// about z, and `Tip` 10 along x under that; and `lods`, each with buffers of `indices` 16-bit indices and `vertices` vertices of one
/// influence, each section four bytes longer where `departing`; a second map of bones follows the skeleton always.
pub fn skeletal_mesh(lods: &[FixtureLod], departing: bool, indices: u32, vertices: u32) -> Vec<u8> {
    skeletal_mesh_listing(&[], lods, departing, indices, vertices)
}

/// [`skeletal_mesh`], listing `morphs` as its morph targets, each an export from one, where it lists any.
pub fn skeletal_mesh_listing(morphs: &[i32], lods: &[FixtureLod], departing: bool, indices: u32, vertices: u32) -> Vec<u8> {
    let drawn: Vec<u16> = (0..indices).map(|k| (k % vertices.max(1)) as u16).collect();
    let placed: Vec<[f32; 3]> = (0..vertices).map(|k| [k as f32, 0.0, 1.0]).collect();
    skeletal_mesh_holding(morphs, lods, departing, &drawn, &placed)
}

/// [`skeletal_mesh_listing`], each level's buffers holding `indices` and a vertex at each of `positions`.
pub fn skeletal_mesh_holding(morphs: &[i32], lods: &[FixtureLod], departing: bool, indices: &[u16], positions: &[[f32; 3]]) -> Vec<u8> {
    let mut w = W::default();
    match morphs {
        [] => object(&mut w),
        _ => {
            name(&mut w, "MorphTargets");
            name(&mut w, "ArrayProperty");
            w.i32(4 + 4 * morphs.len() as i32).i32(0);
            name(&mut w, "ObjectProperty");
            w.u8(0).i32(morphs.len() as i32);
            for &morph in morphs {
                w.i32(morph);
            }
            name(&mut w, "None");
            w.i32(0);
        }
    }
    w.zeros(2 + 28).i32(2);
    for (slot, material) in [("MI_Hair", MATERIAL), ("MI_Face", -1)] {
        w.i32(material);
        name(&mut w, slot);
        w.i32(0).zeros(4 + 4 + 16);
    }
    w.i32(3);
    for (bone, parent) in [("Root", -1), ("Head", 0), ("Tip", 1)] {
        name(&mut w, bone);
        w.i32(parent);
    }
    w.i32(3);
    let half = std::f32::consts::FRAC_1_SQRT_2;
    w.f32(half).f32(0.0).f32(0.0).f32(half).f32(0.0).f32(0.0).f32(0.0).f32(2.0).f32(2.0).f32(2.0);
    w.f32(0.0).f32(0.0).f32(half).f32(half).f32(0.0).f32(0.0).f32(10.0).f32(1.0).f32(1.0).f32(1.0);
    w.f32(0.0).f32(0.0).f32(0.0).f32(1.0).f32(10.0).f32(0.0).f32(0.0).f32(1.0).f32(1.0).f32(1.0);
    w.i32(0).i32(1).zeros(12).i32(0);
    w.i32(1).i32(lods.len() as i32);
    for lod in lods {
        w.u8(1).u8(0).i32(0).i32(lod.inline as i32).i32(2).u16(0).u16(1).i32(lod.sections.len() as i32);
        for s in &lod.sections {
            w.u8(1).u8(0).0.extend(s.slot.to_le_bytes());
            w.u32(s.first).u32(s.triangles).i32(0).u8(3);
            if departing {
                w.i32(7);
            }
            w.i32(1).u32(s.base_vertex).i32(0).i32(s.bones.len() as i32);
            for &bone in &s.bones {
                w.u16(bone);
            }
            w.u32(s.vertices).i32(1).zeros(2).zeros(16).i32(-1).i32(1).u32(9).i32(1).zeros(8).i32(0);
        }
        w.i32(1).u16(0);
        let buffers = buffers(indices, positions);
        w.u32(buffers.len() as u32);
        if lod.inline {
            w.0.extend(buffers);
        }
    }
    w.0
}

fn buffers(indices: &[u16], positions: &[[f32; 3]]) -> Vec<u8> {
    let (mut w, vertices) = (W::default(), positions.len() as u32);
    w.u8(1).u8(0).u8(2).i32(2).u32(indices.len() as u32);
    for &index in indices {
        w.u16(index);
    }
    w.u32(12).u32(vertices).i32(12).u32(vertices);
    for at in positions {
        w.f32(at[0]).f32(at[1]).f32(at[2]);
    }
    w.u8(1).u8(0).u32(1).u32(vertices).i32(0).i32(0).i32(8).u32(vertices).zeros(8 * vertices as usize);
    w.i32(4).u32(vertices).zeros(4 * vertices as usize);
    w.u8(1).u8(0).i32(0).u32(1).u32(vertices).u32(vertices).i32(0).i32(1).u32(2 * vertices);
    for k in 0..vertices {
        w.u8((k % 2) as u8).u8(255);
    }
    w.0
}

/// A `UMorphTarget` export's bytes moving two vertices of the first level's sections `sections`.
pub fn morph_target(sections: &[i32]) -> Vec<u8> {
    morph_target_of(&[(2, sections)])
}

/// A `UMorphTarget` export's bytes of one level moving each vertex of `moved` that far, in the sections `sections`.
pub fn morph_target_moving(moved: &[(u32, [f32; 3])], sections: &[i32]) -> Vec<u8> {
    let mut w = W::default();
    object(&mut w);
    w.u8(1).u8(0).i32(1).u32(moved.len() as u32);
    for (vertex, by) in moved {
        w.f32(by[0]).f32(by[1]).f32(by[2]).zeros(12).u32(*vertex);
    }
    w.i32(4).i32(sections.len() as i32);
    for &s in sections {
        w.i32(s);
    }
    w.i32(0);
    w.0
}

/// A `UMorphTarget` export's bytes holding `levels`, each how many vertices it moves and the sections it moves.
pub fn morph_target_of(levels: &[(u32, &[i32])]) -> Vec<u8> {
    let mut w = W::default();
    object(&mut w);
    w.u8(1).u8(0).i32(levels.len() as i32);
    for &(deltas, sections) in levels {
        w.u32(deltas).zeros(deltas as usize * 28).i32(4).i32(sections.len() as i32);
        for &s in sections {
            w.i32(s);
        }
        w.i32(0);
    }
    w.0
}
