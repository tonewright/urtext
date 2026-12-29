// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use urtext_cursor::{Cursor, Refused};
use urtext_fields::Fields;
use urtext_packages::{Body, Object, Place, Reference, Versions};

use crate::searched::longer_sections;
use crate::skeleton::{self, Bone};
use crate::stripped;
use crate::vertices::DESCRIBED;

const MORPH_TARGETS: &str = "MorphTargets";
const COLOURED: &str = "bHasVertexColors";
const DUPLICATED: u8 = 1;
// A slot may name an overlay material.
const OVERLAID: i32 = Versions::of(6);
// A weight may take two bytes.
const FINER_WEIGHTS: i32 = Versions::of(2);
// A header comes before a level's ray tracing data, and is repeated beside the buffers of a streamed level.
const RAYS_HEADED: i32 = Versions::of(6);
pub(crate) const RAYS_HEADER: usize = 6 * 4;
// More than an engine keeps of a mesh. Levels may share a payload, which a caller then reads once for each.
const MOST_LEVELS: usize = 32;
// Far more than any mesh has. Many small slots can repeat one long name and path, whose copies would multiply.
const MOST_SLOTS: usize = 4_096;

/// One section of a level of detail: a range of triangles that is drawn with one material.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Section {
    /// The index of its material slot among the mesh's slots. In a static mesh it may be past the last slot, and the
    /// engine then draws the section in its default material.
    pub slot: u16,
    /// The section's first index in the level's index buffer.
    pub first: u32,
    /// The number of indices the section draws, three per triangle.
    pub count: u32,
    /// The section's first vertex in the level's buffers. The indices already include it.
    pub base_vertex: u32,
    /// The number of vertices in the section.
    pub vertices: u32,
    /// The bones that the section's vertices use, as indices in the mesh's skeleton. A vertex names its bones by their
    /// place in this list. Empty for a static mesh.
    pub bones: Vec<u16>,
}

/// One level of detail (LOD) of a skeletal or static mesh.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Lod {
    /// The sections, in draw order.
    pub sections: Vec<Section>,
    /// Where the level's buffers lie. [`Place::Absent`] if the cook kept none, as for a server.
    pub place: Place,
    pub(crate) layout: Layout,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Layout {
    // `level` is the level's index, `finer` whether the buffers say if a weight takes two bytes, and `coloured` whether
    // vertex colours follow the skin weights. `tail` is what follows those in Unreal 5.
    Skeletal { level: usize, finer: bool, coloured: bool, tail: Option<Tail> },
    Static,
}

// How an Unreal 5 level writes what follows its skin weights and vertex colours.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Tail {
    pub(crate) cloth: bool,
    // Whether the buffers lie in a payload, where a name is written as its text.
    pub(crate) paid: bool,
    pub(crate) headed: bool,
}

/// A material slot of a mesh: its name and its material.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Slot {
    /// The slot's name (`MI_Bangs`).
    pub name: String,
    /// The path of the package that holds the material. `None` if the slot names no imported material, or if the import
    /// is not resolved yet ([`Header::unlinked`](urtext_packages::Header::unlinked)).
    pub material: Option<String>,
}

/// A cooked `USkeletalMesh`: its material slots, its reference skeleton and its levels of detail.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct SkeletalMesh {
    /// The material slots, which [`Section::slot`] indexes.
    pub slots: Vec<Slot>,
    /// The bones of its reference skeleton, parents before children.
    pub bones: Vec<Bone>,
    /// The levels of detail, most detailed first.
    pub lods: Vec<Lod>,
    // The mesh and each morph target it lists, by their numbers among the package's exports.
    pub(crate) number: usize,
    pub(crate) morphs: Vec<Option<usize>>,
}

impl SkeletalMesh {
    /// The classes that [`SkeletalMesh::read`] reads.
    pub const CLASSES: &[&str] = &["SkeletalMesh"];

    /// Reads `object` as a skeletal mesh. Returns `None` if it is of another class. Fails with [`Refused::Version`] for
    /// an engine before Unreal 4.26, and with [`Refused::Unsupported`] if the mesh is not cooked, a level was cooked out, or a level of Unreal 4 is streamed.
    pub fn read(object: Object) -> Result<Option<SkeletalMesh>, Refused> {
        if !object.is_a(SkeletalMesh::CLASSES) {
            return Ok(None);
        }
        let mut c = Body::of(object)?;
        c.versions().need_release()?;
        let (mut morphs, mut coloured) = (Vec::new(), false);
        c.properties(|tag| {
            if tag.is(MORPH_TARGETS) {
                let number = |target| if let Some(Reference::Exported(number)) = target { Some(number) } else { None };
                morphs = tag.objects().unwrap_or_default().into_iter().map(number).collect();
            } else if tag.is(COLOURED) {
                coloured = tag.boolean().unwrap_or_default();
            }
            Ok(())
        })?;
        c.skip(stripped::SIZE)?;
        c.pass_reals(7)?;
        let overlaid = c.versions().since(OVERLAID)?;
        let slots = slots(&mut c, Slots { sourced: true, overlaid })?;
        let bones = skeleton::read(&mut c)?;
        if !c.bool()? {
            return Err(Refused::unsupported("an uncooked mesh"));
        }
        let count = c.count()?;
        if !(1..=MOST_LEVELS).contains(&count) {
            return Err(Refused::Malformed("a mesh's level count"));
        }
        let levels = Levels { slots: slots.len(), bones: bones.len(), longer: longer_sections(&c), coloured };
        let lods = (0..count).map(|level| levels.read(&mut c, level)).collect::<Result<_, Refused>>()?;
        Ok(Some(SkeletalMesh { slots, bones, lods, number: object.number(), morphs }))
    }
}

// How a mesh's slots are written: whether one may state the name it was imported under, and whether it names an overlay
// material.
#[derive(Clone, Copy)]
pub(crate) struct Slots {
    pub(crate) sourced: bool,
    pub(crate) overlaid: bool,
}

pub(crate) fn slots(c: &mut Body, written: Slots) -> Result<Vec<Slot>, Refused> {
    let count = c.count()?;
    if count > MOST_SLOTS {
        return Err(Refused::Malformed("a mesh's slot count"));
    }
    (0..count).map(|_| slot(c, written)).collect()
}

fn slot(c: &mut Body, Slots { sourced, overlaid }: Slots) -> Result<Slot, Refused> {
    let material = match c.reference()? {
        Some(Reference::Imported { package, .. }) => Some(package.into_owned()),
        _ => None,
    };
    let name = c.name()?.into_owned();
    if sourced && c.bool()? {
        c.skip(8)?;
    }
    c.skip(4 + 4 + 16 + if overlaid { 4 } else { 0 })?;
    Ok(Slot { name, material })
}

// What reading a skeletal mesh's levels takes from the rest of it: how many slots and bones it has, whether its sections are
// longer, and whether it has vertex colours.
struct Levels {
    slots: usize,
    bones: usize,
    longer: bool,
    coloured: bool,
}

impl Levels {
    fn read(&self, c: &mut Body, level: usize) -> Result<Lod, Refused> {
        c.skip(stripped::SIZE)?;
        if c.bool()? {
            return Err(Refused::unsupported("a mesh level that the cook removed"));
        }
        let inlined = c.bool()?;
        let versions = c.versions();
        c.list(2)?;
        let (mut sections, mut cloth) = (Vec::new(), false);
        for _ in 0..c.count()? {
            let (section, dressed) = section(c, self.longer, versions.five())?;
            cloth |= dressed;
            sections.push(section);
        }
        if sections.iter().any(|section| usize::from(section.slot) >= self.slots) {
            return Err(Refused::Malformed("a section's slot"));
        }
        if sections.iter().flat_map(|section| &section.bones).any(|&bone| usize::from(bone) >= self.bones) {
            return Err(Refused::Malformed("a section's bone"));
        }
        c.list(2)?;
        let size = c.u32()?;
        // Unreal 5.8 keeps a level's buffers as a payload even if they are inline, and shares its version with 5.7. In 5.7
        // the buffers come next, and their first bytes make a number past any payload's.
        let paid = inlined && c.numbers_a_payload();
        let place = if inlined && !paid {
            let place = Place::Uexp(c.place(), u64::from(size));
            c.skip(size as usize)?;
            place
        } else if versions.five() {
            let place = c.bulk()?;
            if place != Place::Absent {
                described(c, versions, cloth)?;
            }
            place
        } else {
            return Err(Refused::unsupported("a mesh level in a separate file"));
        };
        let headed = versions.since(RAYS_HEADED)?;
        let tail = versions.five().then_some(Tail { cloth, paid: !inlined || paid, headed });
        Ok(Lod { sections, place, layout: Layout::Skeletal { level, finer: versions.since(FINER_WEIGHTS)?, coloured: self.coloured, tail } })
    }
}

// Also returns whether cloth is mapped to it.
fn section(c: &mut Cursor, longer: bool, five: bool) -> Result<(Section, bool), Refused> {
    let classes = stripped::read(c)?.class;
    let slot = u16::try_from(c.i16()?).map_err(|_| Refused::Malformed("a section's slot"))?;
    let first = c.u32()?;
    let count = c.u32()?.checked_mul(3).ok_or(Refused::Malformed("a section's triangles"))?;
    c.skip(4 + 1)?;
    if longer {
        c.skip(4)?;
    }
    c.skip(if five { 4 + 4 } else { 4 })?;
    let base_vertex = c.u32()?;
    let mut cloth = 0;
    // Unreal 5 keeps a cloth mapping for each of several levels.
    for _ in 0..if five { c.count()? } else { 1 } {
        cloth += c.list(64)?;
    }
    let mut bones = Vec::new();
    for _ in 0..c.count()? {
        bones.push(c.u16()?);
    }
    let vertices = c.u32()?;
    c.skip(4 + 2 + 16 + 4)?;
    if classes & DUPLICATED == 0 {
        c.list(4)?;
        c.list(8)?;
    }
    c.skip(4)?;
    Ok((Section { slot, first, count, base_vertex, vertices, bones }, cloth > 0))
}

// Passes over the element size, count and flags of each buffer, which a streamed level states beside its buffers.
fn described(c: &mut Cursor, versions: Versions, cloth: bool) -> Result<(), Refused> {
    let indices = 1 + 4;
    let skin = 4 * if versions.since(FINER_WEIGHTS)? { 7 } else { 6 };
    c.skip(indices + DESCRIBED + skin)?;
    if cloth {
        c.list(8 + 4)?;
        c.skip(2 * 4)?;
    }
    c.list(8)?;
    c.skip(if versions.since(RAYS_HEADED)? { RAYS_HEADER } else { 0 })
}
