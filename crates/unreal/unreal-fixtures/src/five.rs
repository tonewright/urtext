// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::moved::{in_target, on_card};
use crate::{nameless, Engine, FiveMoved, Typed, Usmap, STILL_DEPARTS, W};

/// The names used by this crate's Unreal 5 mesh, morph target and texture, in the order their package must list them.
pub(crate) const FIVE_NAMES: [&str; 8] = ["None", "MI_Hair", "MI_Face", "Root", "Head", "PF_BC7", "PF_DXT1", "Profile"];

/// How the vertices of a [`FiveMesh`] store their influences, the bones that move them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FiveSkin {
    /// Two influences a vertex, with 8-bit bones and 8-bit weights.
    Bytes,
    /// Two influences a vertex, with 16-bit bones and 8-bit weights.
    Wide,
    /// Two influences a vertex, with 8-bit bones and 16-bit weights, as from Unreal 5.2 on.
    Finer,
    /// `n + 1` influences for vertex `n`, with 8-bit bones and 8-bit weights.
    Varying,
}

/// Where a level of a [`FiveMesh`] stores its buffers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FiveBuffers {
    /// In the export, with the level.
    Inline,
    /// In the export too, but stated as the package's bulk data of this index, as in Unreal 5.8.
    Paid(u32),
    /// In the `.ubulk`, from its start, as the bulk data of this index. Before Unreal 5.2 the level holds a header
    /// instead.
    Apart(u32),
    /// Nowhere, as the cook left them out.
    Gone,
}

/// A `USkeletalMesh` as Unreal 5 cooks it, with two equal levels (LODs).
#[derive(Clone, Copy, Debug)]
pub struct FiveMesh {
    /// The engine that cooked it.
    pub engine: Engine,
    /// How its vertices store their bones.
    pub skin: FiveSkin,
    /// Where each level stores its buffers.
    pub buffers: [FiveBuffers; 2],
    /// The number of cloth mappings of each level's first section. Zero means no cloth.
    pub cloth: u32,
    /// Whether its vertices have colours.
    pub coloured: bool,
    /// The vertices that each morph target moves in every level, if the cook packed them for the GPU.
    pub moved: Option<&'static [&'static [FiveMoved]]>,
}

/// Returns mappings for the classes of this crate's objects without property names.
pub fn five_mappings() -> Usmap {
    const OBJECT: Typed = Typed::Plain(4);
    let structs = vec![("SkeletalMesh", None, 2, vec![(0, 1, "MorphTargets", Typed::Array(&OBJECT)), (1, 1, "bHasVertexColors", Typed::Plain(1))]), ("StaticMesh", None, 2, vec![(0, 1, STILL_DEPARTS[0], Typed::Plain(1)), (1, 1, STILL_DEPARTS[1], Typed::Plain(1))]), ("MorphTarget", None, 0, vec![]), ("Texture2D", None, 1, vec![(0, 1, "SRGB", Typed::Plain(1))])];
    Usmap { structs, ..Usmap::default() }
}

pub(crate) fn name(w: &mut W, text: &str) {
    let at = FIVE_NAMES.iter().position(|held| *held == text).expect("a fixture name");
    w.u32(at as u32 + 1).u32(0);
}

impl FiveMesh {
    /// Returns the export's bytes, with `morphs` as its morph targets, given as export references from 1.
    ///
    /// The slots are `MI_Hair`, whose material is the package's first import, and `MI_Face`. The bones are `Root` and
    /// its child `Head`, 10 along z. Each level has a section of one triangle in `MI_Face` and an empty one in
    /// `MI_Hair`.
    pub fn bytes(&self, morphs: &[i32]) -> Vec<u8> {
        let mut w = W::default();
        w.0.extend(nameless(if self.coloured { &[(0, false), (1, false)] } else { &[(0, false)] }));
        w.i32(morphs.len() as i32);
        morphs.iter().for_each(|&morph| _ = w.i32(morph));
        if self.coloured {
            w.u8(1);
        }
        w.i32(0).zeros(2 + 7 * 8).i32(2);
        for (slot, material) in [("MI_Hair", -1), ("MI_Face", 0)] {
            w.i32(material);
            name(&mut w, slot);
            w.i32(0).zeros(4 + 4 + 16);
            if self.engine == Engine::Five6 {
                w.i32(-1);
            }
        }
        w.i32(2);
        for (bone, parent) in [("Root", -1), ("Head", 0)] {
            name(&mut w, bone);
            w.i32(parent);
        }
        w.i32(2);
        for up in [0.0f64, 10.0] {
            for real in [0.0, 0.0, 0.0, 1.0, 0.0, 0.0, up, 1.0, 1.0, 1.0] {
                w.0.extend(real.to_le_bytes());
            }
        }
        w.i32(0).i32(1).i32(2);
        for place in self.buffers {
            let buffers = self.level_buffers(place != FiveBuffers::Inline);
            w.u8(1).u8(0).i32(0).i32(i32::from(matches!(place, FiveBuffers::Inline | FiveBuffers::Paid(_)))).i32(1).u16(0).i32(2);
            // The cloth mappings are one list for each LOD bias, of which there are two.
            w.u8(1).u8(1).u16(1).u32(0).u32(1).i32(0).u8(3).i32(1).i32(1).u32(0);
            w.i32(2).u32(self.cloth).zeros(64 * self.cloth as usize).u32(0);
            w.i32(2).u16(0).u16(1).u32(3).i32(1).zeros(2 + 16).i32(-1).i32(0);
            w.u8(1).u8(1).u16(0).u32(3).u32(0).i32(0).u8(3).i32(1).i32(1).u32(3).i32(0).i32(0).u32(0).i32(1).zeros(2 + 16).i32(-1).i32(0);
            w.i32(1).u16(0).u32(buffers.len() as u32);
            match place {
                FiveBuffers::Inline => w.0.extend(&buffers),
                FiveBuffers::Paid(n) => w.u32(n).0.extend(&buffers),
                FiveBuffers::Apart(_) if self.engine <= Engine::Five0 => _ = w.u32(0x1_0100).u32(buffers.len() as u32).u32(buffers.len() as u32).u64(0),
                FiveBuffers::Apart(n) => _ = w.u32(n),
                FiveBuffers::Gone if self.engine <= Engine::Five0 => _ = w.u32(0x20).zeros(4 + 4 + 8),
                FiveBuffers::Gone => _ = w.i32(-1),
            }
            if !matches!(place, FiveBuffers::Inline | FiveBuffers::Gone) {
                self.told(&mut w);
            }
        }
        w.0
    }

    fn told(&self, w: &mut W) {
        w.u8(2).u32(3).zeros(16 + 8 + 8).zeros(if self.engine >= Engine::Five2 { 28 } else { 24 });
        if self.cloth > 0 {
            w.u32(2).zeros(2 * 12 + 8);
        }
        w.u32(1);
        name(w, "Profile");
        w.zeros(if self.engine >= Engine::Five6 { 24 } else { 0 });
    }

    /// Returns a level's buffers: indices 2, 1, 0, and vertices at 0, 1 and 2 along x. Bone 1 moves each vertex fully,
    /// but with [`FiveSkin::Varying`] bone 0 takes `n`/255 of vertex `n`. A skin weight profile follows, named by text
    /// if `paid`, which is for buffers stored as bulk data.
    pub fn level_buffers(&self, paid: bool) -> Vec<u8> {
        let mut w = W::default();
        w.u8(1).u8(0).u8(2).i32(2).i32(3).u16(2).u16(1).u16(0);
        w.i32(12).i32(3).i32(12).i32(3);
        (0..3).for_each(|x| _ = w.f32(x as f32).f32(0.0).f32(0.0));
        w.u8(1).u8(0).u32(1).u32(3).i32(0).i32(0).i32(8).u32(3).zeros(24).i32(4).u32(3).zeros(12);
        let mut data = W::default();
        let mut looked = Vec::new();
        for vertex in 0..3u8 {
            looked.push((data.0.len() as u32) << 8 | u32::from(vertex + 1));
            match self.skin {
                FiveSkin::Bytes => _ = data.u8(1).u8(0).u8(255).u8(0),
                FiveSkin::Wide => _ = data.u16(1).u16(0).u8(255).u8(0),
                FiveSkin::Finer => _ = data.u8(1).u8(0).u16(65_535).u16(0),
                FiveSkin::Varying => {
                    data.u8(1).zeros(vertex.into()).u8(255 - vertex);
                    (0..vertex).for_each(|_| _ = data.u8(1));
                }
            }
        }
        let (finer, varying) = (self.skin == FiveSkin::Finer, self.skin == FiveSkin::Varying);
        w.u8(1).u8(0).i32(varying.into()).u32(if varying { 3 } else { 2 }).u32(6).u32(3).i32((self.skin == FiveSkin::Wide).into());
        if self.engine >= Engine::Five2 {
            w.i32(finer.into());
        }
        w.i32(1).u32(data.0.len() as u32).0.extend(data.0);
        w.u8(1).u8(0).u32(if varying { 3 } else { 0 }).i32(4).u32(if varying { 3 } else { 0 });
        if varying {
            looked.into_iter().for_each(|word| _ = w.u32(word));
        }
        if self.coloured {
            w.zeros(2).i32(4).u32(3).i32(4).u32(3).zeros(3 * 4);
        }
        if self.cloth > 0 {
            w.zeros(2).i32(64).u32(1).zeros(64).u32(2).zeros(2 * 12);
        }
        w.u32(1);
        if paid { _ = w.fstring("Profile") } else { name(&mut w, "Profile") }
        w.u32(2).zeros(2).u32(2).zeros(2).u8(2).u32(1).zeros(8);
        if self.engine >= Engine::Five6 {
            w.zeros(24).i32(1).u32(5).zeros(5);
        } else {
            w.u32(5).zeros(5);
        }
        w.u32(self.moved.is_some().into());
        if let Some(moved) = self.moved {
            on_card(&mut w, moved);
        }
        // No vertex attributes and no edges.
        w.zeros(4 + 2);
        w.0
    }
}

/// A `UMorphTarget` as Unreal 5 cooks it.
#[derive(Clone, Copy, Debug)]
pub struct FiveMorph {
    /// The number of levels, at most two.
    pub levels: usize,
    /// Whether each level names the file it was imported from, as from Unreal 5.5 on.
    pub sourced: bool,
    /// What it states about its cook, from Unreal 5.7 on. `None` before.
    pub cooked: Option<FiveCooked>,
    /// The vertices it moves in each level, if the cook kept them unpacked.
    pub moved: Option<[&'static [FiveMoved]; 2]>,
}

/// What a [`FiveMorph`] of Unreal 5.7 or later states about its cook.
#[derive(Clone, Copy, Debug)]
pub enum FiveCooked {
    /// It is not cooked.
    Not,
    /// It is cooked, and packs no movement.
    Loose,
    /// It is cooked, and packs the movement of the first level's vertices in batches.
    Packed {
        /// The vertices it moves.
        moved: &'static [FiveMoved],
        /// Whether a batch's bits follow the previous batch directly, or start on a 32-bit word.
        close: bool,
        /// The unit, in bits, of a batch's stated offset.
        unit: usize,
    },
}

impl FiveMorph {
    /// Returns the export's bytes, which name `section` in each level. Without movement to write, the first level
    /// states 2 moved vertices and the second 7.
    pub fn bytes(&self, section: i32) -> Vec<u8> {
        let mut w = W::default();
        w.0.extend(nameless(&[]));
        w.i32(0).u8(1).u8(0);
        if let Some(cooked) = self.cooked {
            w.i32((!matches!(cooked, FiveCooked::Not)).into());
        }
        w.i32(self.levels as i32);
        for (level, count) in [2, 7].into_iter().take(self.levels).enumerate() {
            let count = match self.cooked {
                Some(FiveCooked::Packed { moved, .. }) if level == 0 => moved.len() as u32,
                _ => count,
            };
            match self.moved.map(|moved| moved[level]) {
                None => _ = w.i32(1).u32(count),
                Some(moved) => {
                    w.i32(0).u32(moved.len() as u32);
                    for (vertex, by, normal) in moved {
                        by.iter().chain(normal).for_each(|&number| _ = w.f32(number));
                        w.u32(*vertex);
                    }
                }
            }
            w.i32(3).i32(1).i32(section).i32(0);
            if self.sourced {
                w.fstring("Hat.fbx");
            }
        }
        match self.cooked {
            None | Some(FiveCooked::Not) => {}
            Some(FiveCooked::Loose) => _ = w.i32(0),
            Some(FiveCooked::Packed { moved, close, unit }) => {
                w.i32(1).i32(self.levels as i32);
                [moved, &[]].iter().take(self.levels).for_each(|moved| in_target(&mut w, moved, close, unit));
            }
        }
        w.0
    }
}

/// Returns a `UTexture2D` export's bytes as Unreal 5 cooks it, in the format `PF_BC7`. Each of `levels` is a mip's side
/// in pixels and its bulk data: an index, or before Unreal 5.2 a header and the bytes. `kept` states, from Unreal 5.3
/// on, whether the mips are its own. `copied` adds a copy for the CPU.
pub fn five_texture(kept: Option<bool>, copied: bool, levels: &[(u32, Vec<u8>)]) -> Vec<u8> {
    let mut w = W::default();
    w.0.extend(nameless(&[(0, true)]));
    w.i32(0).u8(1).u8(0).u8(1).u8(0).i32(1);
    if let Some(kept) = kept {
        w.i32(kept.into());
    }
    for (format, whole) in [("PF_BC7", true), ("PF_DXT1", false)] {
        name(&mut w, format);
        let from = w.0.len();
        w.u64(0).zeros(16);
        if whole {
            w.u32(64).u32(64).u32(1 | if copied { 1 << 29 } else { 0 }).fstring("PF_BC7");
            if copied {
                w.zeros(12 + 2).u64(5).zeros(5);
            }
            w.i32(0).i32(levels.len() as i32);
            for (size, found) in levels {
                w.0.extend(found);
                w.u32(*size).u32(*size).u32(1);
            }
            w.i32(0);
        }
        let len = (w.0.len() - from) as u64;
        w.0[from..from + 8].copy_from_slice(&len.to_le_bytes());
    }
    name(&mut w, "None");
    w.0
}
