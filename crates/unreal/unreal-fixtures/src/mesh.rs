// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::package::MATERIAL;
use crate::{name, object, Tagged, W, NAMES};

/// A section of a [`FixtureLod`].
pub struct FixtureSection {
    /// The index of its material slot.
    pub slot: i16,
    /// The first of its indices.
    pub first: u32,
    /// The number of triangles.
    pub triangles: u32,
    /// The first of its vertices.
    pub base_vertex: u32,
    /// The number of vertices.
    pub vertices: u32,
    /// The bone map: the skeleton's bones that its vertices refer to.
    pub bones: Vec<u16>,
}

/// A level (LOD) of a skeletal mesh.
pub struct FixtureLod {
    /// The sections.
    pub sections: Vec<FixtureSection>,
    /// Whether its buffers lie in the export. If not, only their size is stated.
    pub inline: bool,
}

/// Returns a `USkeletalMesh` export's bytes as Unreal 4 cooks it. Each level has `indices` 16-bit indices and
/// `vertices` vertices of one influence. `departing` makes sections four bytes longer.
///
/// The slots are `MI_Hair`, whose material is `/Game/Body/MI_Hair`, and `MI_Face`, which has none. `Root` is rotated 90
/// degrees about x and scaled by 2. Its child `Head` lies 10 along z, rotated 90 degrees about z, and `Tip` 10 along x
/// from there. A second map of bones always follows the skeleton, which the engine does not write.
pub fn skeletal_mesh(lods: &[FixtureLod], departing: bool, indices: u32, vertices: u32) -> Vec<u8> {
    skeletal_mesh_listing(&[], lods, departing, indices, vertices)
}

/// Returns a [`skeletal_mesh`] with `morphs` as its morph targets, given as export references from 1.
pub fn skeletal_mesh_listing(morphs: &[i32], lods: &[FixtureLod], departing: bool, indices: u32, vertices: u32) -> Vec<u8> {
    let drawn: Vec<u16> = (0..indices).map(|k| (k % vertices.max(1)) as u16).collect();
    let placed: Vec<[f32; 3]> = (0..vertices).map(|k| [k as f32, 0.0, 1.0]).collect();
    skeletal_mesh_holding(morphs, lods, departing, &drawn, &placed)
}

/// Returns a [`skeletal_mesh_listing`] whose levels hold `indices` and a vertex at each of `positions`.
pub fn skeletal_mesh_holding(morphs: &[i32], lods: &[FixtureLod], departing: bool, indices: &[u16], positions: &[[f32; 3]]) -> Vec<u8> {
    cooked(morphs, lods, departing, indices, positions, &[])
}

/// Returns a [`skeletal_mesh_holding`] without morph targets that says it has vertex colours, and whose levels hold
/// `colours`, blue first, after their skin weights.
pub fn skeletal_mesh_coloured(lods: &[FixtureLod], indices: &[u16], positions: &[[f32; 3]], colours: &[[u8; 4]]) -> Vec<u8> {
    cooked(&[], lods, false, indices, positions, colours)
}

fn cooked(morphs: &[i32], lods: &[FixtureLod], departing: bool, indices: &[u16], positions: &[[f32; 3]], colours: &[[u8; 4]]) -> Vec<u8> {
    let mut w = W::default();
    match (morphs, colours) {
        ([], []) => object(&mut w),
        _ => {
            if !colours.is_empty() {
                Tagged(&NAMES).boolean(&mut w, "bHasVertexColors", true);
            }
            if !morphs.is_empty() {
                Tagged(&NAMES).array(&mut w, "MorphTargets", "ObjectProperty", morphs.len(), &morphs.iter().flat_map(|morph| morph.to_le_bytes()).collect::<Vec<_>>());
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
    skeleton(&mut w, &NAMES);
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
        let buffers = buffers(indices, positions, colours);
        w.u32(buffers.len() as u32);
        if lod.inline {
            w.0.extend(buffers);
        }
    }
    w.0
}

fn buffers(indices: &[u16], positions: &[[f32; 3]], colours: &[[u8; 4]]) -> Vec<u8> {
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
    if !colours.is_empty() {
        w.u8(1).u8(0).u32(0).i32(4).u32(0);
        w.u8(1).u8(0).u32(4).u32(colours.len() as u32).i32(4).u32(colours.len() as u32);
        for colour in colours {
            w.0.extend(colour);
        }
    }
    w.0
}

/// Returns a `UMorphTarget` export's bytes with one level, which moves vertex 0 twice, by nothing, and names
/// `sections`.
pub fn morph_target(sections: &[i32]) -> Vec<u8> {
    morph_target_of(&[(2, sections)])
}

/// Returns a `UMorphTarget` export's bytes with one level, which moves the vertices of `moved` and names `sections`.
pub fn morph_target_moving(moved: &[(u32, [f32; 3])], sections: &[i32]) -> Vec<u8> {
    morph_target_levels(&[(moved, sections)])
}

/// Returns a `UMorphTarget` export's bytes. Each of `levels` is how many times it moves vertex 0, by nothing, and the
/// sections it names.
pub fn morph_target_of(levels: &[(u32, &[i32])]) -> Vec<u8> {
    let moved: Vec<_> = levels.iter().map(|&(deltas, _)| vec![(0, [0.0; 3]); deltas as usize]).collect();
    morph_target_levels(&moved.iter().zip(levels).map(|(moved, &(_, sections))| (&moved[..], sections)).collect::<Vec<_>>())
}

type Morphed<'a> = (&'a [(u32, [f32; 3])], &'a [i32]);

fn morph_target_levels(levels: &[Morphed]) -> Vec<u8> {
    let mut w = W::default();
    object(&mut w);
    w.u8(1).u8(0).i32(levels.len() as i32);
    for &(moved, sections) in levels {
        w.u32(moved.len() as u32);
        for (vertex, by) in moved {
            w.f32(by[0]).f32(by[1]).f32(by[2]).zeros(12).u32(*vertex);
        }
        w.i32(4).i32(sections.len() as i32);
        for &s in sections {
            w.i32(s);
        }
        w.i32(0);
    }
    w.0
}

pub(crate) fn skeleton(w: &mut W, names: &[&str]) {
    w.i32(3);
    for (bone, parent) in [("Root", -1), ("Head", 0), ("Tip", 1)] {
        Tagged(names).name(w, bone);
        w.i32(parent);
    }
    w.i32(3);
    let half = std::f32::consts::FRAC_1_SQRT_2;
    w.f32(half).f32(0.0).f32(0.0).f32(half).f32(0.0).f32(0.0).f32(0.0).f32(2.0).f32(2.0).f32(2.0);
    w.f32(0.0).f32(0.0).f32(half).f32(half).f32(0.0).f32(0.0).f32(10.0).f32(1.0).f32(1.0).f32(1.0);
    w.f32(0.0).f32(0.0).f32(0.0).f32(1.0).f32(10.0).f32(0.0).f32(0.0).f32(1.0).f32(1.0).f32(1.0);
    w.i32(0).i32(1).zeros(12).i32(0);
}
