// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::moved::{in_target, on_card};
use crate::{nameless, Engine, FiveMoved, Typed, Usmap, STILL_DEPARTS, W};

/// The names a mesh, a morph target and a texture of [`Bundle`](crate::Bundle)s hold, in its order.
pub const FIVE_NAMES: [&str; 8] = ["None", "MI_Hair", "MI_Face", "Root", "Head", "PF_BC7", "PF_DXT1", "Profile"];

/// How the vertices of a fixture mesh of Unreal 5 keep the bones moving them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FiveSkin {
    /// Two a vertex, bones and weights of a byte each.
    Bytes,
    /// Two a vertex, bones of two bytes and weights of one.
    Wide,
    /// Two a vertex, bones of a byte and weights of two, as from 5.2 on.
    Finer,
    /// As many as each vertex's number and one, of a byte each.
    Varying,
}

/// Where a level of a fixture mesh of Unreal 5 keeps its buffers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FiveBuffers {
    /// Written where the level is.
    Inline,
    /// There too, as its package's payload of this number, as 5.8 does.
    Paid(u32),
    /// In the `.ubulk`, from its start: this payload, or before 5.2 its own header.
    Apart(u32),
    /// Nowhere: the cook left them out.
    Gone,
}

/// A fixture `USkeletalMesh` as Unreal 5 cooks one, of two levels alike.
#[derive(Clone, Copy, Debug)]
pub struct FiveMesh {
    /// The engine that cooked it.
    pub engine: Engine,
    /// Its vertices' bones.
    pub skin: FiveSkin,
    /// Where each level's buffers are.
    pub buffers: [FiveBuffers; 2],
    /// How many mappings its first section's cloth has.
    pub cloth: u32,
    /// Whether its vertices have colours.
    pub coloured: bool,
    /// How far each of its morph targets moves each level's vertices, where its cook packed that for the graphics card.
    pub moved: Option<&'static [&'static [FiveMoved]]>,
}

/// Mappings for the classes these fixtures are of.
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
    /// The export's bytes: slots `MI_Hair`, in the material of the package's first import, and `MI_Face`; bones `Root` and
    /// `Head`, 10 along z under it; in each level a section of `MI_Face` drawing a triangle of three vertices and one of `MI_Hair` drawing none, and
    /// `morphs`, the exports that are its morph targets.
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
            // Cloth is mapped for two levels.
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

    /// A level's buffers: indices 2, 1, 0; vertices at 0, 1 and 2 along x; bone 1 moving each wholly, but where they vary, by
    /// all but a 255th times its number, which is bone 0's; and a profile of other weights, named by its text where they are
    /// `paid` for, as a payload.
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
        // The attributes of its vertices, and that it has no edges.
        w.zeros(4 + 2);
        w.0
    }
}

/// How a fixture `UMorphTarget` of Unreal 5 is written.
#[derive(Clone, Copy, Debug)]
pub struct FiveMorph {
    /// How many levels it has, two at most.
    pub levels: usize,
    /// Whether it names the file it was made from, as from 5.5 on.
    pub sourced: bool,
    /// What it says of its cook, as from 5.7 on; none before.
    pub cooked: Option<FiveCooked>,
    /// How far it moves vertices of each level, where the cook kept that as it was.
    pub moved: Option<[&'static [FiveMoved]; 2]>,
}

/// What a fixture `UMorphTarget` of Unreal 5.7 on says of its cook.
#[derive(Clone, Copy, Debug)]
pub enum FiveCooked {
    /// That it is not cooked.
    Not,
    /// That it is, and packs nothing.
    Loose,
    /// That it packs how far it moves the first level's vertices, each batch right after the one before or on a word of its own,
    /// saying where it begins in units of so many bits.
    Packed {
        /// The movement.
        moved: &'static [FiveMoved],
        /// Whether each follows the one before.
        close: bool,
        /// The bits of a unit.
        unit: usize,
    },
}

impl FiveMorph {
    /// The export's bytes: two vertices of the first level's section `section` moved, and seven of the second's.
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

/// A `UTexture2D` export's bytes as Unreal 5 cooks one, in the format `PF_BC7`, a level at each of `levels`: its size and what
/// its bytes are found by, a payload's number, or before 5.2 its own header and bytes. `kept` is whether the levels are its
/// own, which nothing says before 5.3; `copied` is whether it keeps a copy for the processor.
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
