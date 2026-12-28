// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::bulk::Place;
use crate::object::Located;
use crate::versions::Versions;
use crate::{bulk, property, skeleton, Bone, Header, Object, Reference};
use urtext_cursor::{Cursor, Refused};
use urtext_fields::Fields;

const MORPH_TARGETS: &str = "MorphTargets";
const COLOURED: &str = "bHasVertexColors";
const DUPLICATED: u8 = 1;
// Unreal 5.6: a slot may name an overlay material.
const OVERLAID: i32 = 1017;
// Unreal 5.2: a weight may take two bytes.
const FINER_WEIGHTS: i32 = 1009;
// Unreal 5.6: a header comes before a level's ray tracing data, and is repeated beside the buffers of a streamed level.
const RAYS_HEADED: i32 = 1017;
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
    // `level` is the level's index, and `finer` whether the buffers say if a weight takes two bytes. `tail` is what
    // follows the skin weights in Unreal 5.
    Skeletal { level: usize, finer: bool, tail: Option<Tail> },
    Static,
}

// How an Unreal 5 level writes what follows its skin weights.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Tail {
    pub(crate) coloured: bool,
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
    /// is not resolved yet ([`Header::unlinked`]).
    pub material: Option<String>,
}

/// A cooked `USkeletalMesh`: its material slots, its reference skeleton and its levels of detail.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct SkeletalMesh {
    /// The material slots, which [`Section::slot`] indexes.
    pub slots: Vec<Slot>,
    /// The reference skeleton, parents before children.
    pub skeleton: Vec<Bone>,
    /// The levels of detail, most detailed first.
    pub lods: Vec<Lod>,
    pub(crate) morphs: Vec<i32>,
    pub(crate) number: usize,
}

impl SkeletalMesh {
    /// The classes that [`SkeletalMesh::read`] reads.
    pub const CLASSES: &[&str] = &["SkeletalMesh"];

    /// Reads `object` as a skeletal mesh. Returns `None` if it is of another class. Fails with [`Refused::Unsupported`]
    /// if the mesh is not cooked, a level was cooked out, or a level of Unreal 4 is streamed.
    pub fn read(object: Object) -> Result<Option<SkeletalMesh>, Refused> {
        if !object.is_a(SkeletalMesh::CLASSES) {
            return Ok(None);
        }
        let (package, export) = (object.header(), object.export());
        let Located { data, at, .. } = object.located()?;
        let mut c = Cursor::new(data);
        let (mut morphs, mut coloured) = (Vec::new(), false);
        property::tagged(&mut c, package, export, |tag| {
            if tag.is(package, MORPH_TARGETS) {
                morphs = tag.objects().unwrap_or_default();
            } else if tag.is(package, COLOURED) {
                coloured = tag.boolean().unwrap_or_default();
            }
            Ok(())
        })?;
        c.skip(crate::stripped::SIZE)?;
        package.versions.pass_reals(&mut c, 7)?;
        let slots = slots(&mut c, package, true, package.versions.since(OVERLAID)?)?;
        let skeleton = skeleton::read(&mut c, package)?;
        if !c.bool()? {
            return Err(Refused::unsupported("an uncooked mesh"));
        }
        let count = c.count()?;
        if !(1..=MOST_LEVELS).contains(&count) {
            return Err(Refused::Malformed("a mesh's level count"));
        }
        let longer = package.longer_sections();
        let mut lods = Vec::new();
        for level in 0..count {
            lods.push(lod(&mut c, package, at, level, [longer, coloured], [slots.len(), skeleton.len()])?);
        }
        Ok(Some(SkeletalMesh { slots, skeleton, lods, morphs, number: object.number() }))
    }
}

// `sourced` is whether a slot may state the name it was imported under, `overlaid` whether it names an overlay
// material.
pub(crate) fn slots(c: &mut Cursor, package: &Header, sourced: bool, overlaid: bool) -> Result<Vec<Slot>, Refused> {
    let count = c.count()?;
    if count > MOST_SLOTS {
        return Err(Refused::Malformed("a mesh's slot count"));
    }
    (0..count).map(|_| slot(c, package, sourced, overlaid)).collect()
}

fn slot(c: &mut Cursor, package: &Header, sourced: bool, overlaid: bool) -> Result<Slot, Refused> {
    let material = match package.reference(c.i32()?) {
        Some(Reference::Imported { package, .. }) => Some(package.into_owned()),
        _ => None,
    };
    let name = package.name(c)?;
    if sourced && c.bool()? {
        c.skip(8)?;
    }
    c.skip(4 + 4 + 16 + if overlaid { 4 } else { 0 })?;
    Ok(Slot { name: package.spelled(name).into_owned(), material })
}

fn lod(c: &mut Cursor, package: &Header, at: u64, level: usize, [longer, coloured]: [bool; 2], [slots, bones]: [usize; 2]) -> Result<Lod, Refused> {
    c.skip(crate::stripped::SIZE)?;
    if c.bool()? {
        return Err(Refused::unsupported("a mesh level that the cook removed"));
    }
    let inlined = c.bool()?;
    let five = package.versions.five();
    c.list(2)?;
    let (mut sections, mut cloth) = (Vec::new(), false);
    for _ in 0..c.count()? {
        let (section, dressed) = section(c, longer, five)?;
        cloth |= dressed;
        sections.push(section);
    }
    if sections.iter().any(|s| usize::from(s.slot) >= slots) {
        return Err(Refused::Malformed("a section's slot"));
    }
    if sections.iter().flat_map(|s| &s.bones).any(|&b| usize::from(b) >= bones) {
        return Err(Refused::Malformed("a section's bone"));
    }
    c.list(2)?;
    let size = c.u32()?;
    // Unreal 5.8 keeps a level's buffers as a payload even if they are inline, and shares its version with 5.7. In 5.7
    // the buffers come next, and their first bytes make a number past any payload's.
    let paid = inlined && c.clone().i32().is_ok_and(|n| package.payload(n));
    let buffers = if inlined && !paid {
        let place = Place::Uexp(at + c.at() as u64, u64::from(size));
        c.skip(size as usize)?;
        place
    } else if five {
        let place = bulk::bulk(c, package, at)?;
        if place != Place::Absent {
            told(c, package.versions, cloth)?;
        }
        place
    } else {
        return Err(Refused::unsupported("a mesh level in a separate file"));
    };
    let headed = package.versions.since(RAYS_HEADED)?;
    let tail = five.then_some(Tail { coloured, cloth, paid: !inlined || paid, headed });
    Ok(Lod { sections, place: buffers, layout: Layout::Skeletal { level, finer: package.versions.since(FINER_WEIGHTS)?, tail } })
}

fn section(c: &mut Cursor, longer: bool, five: bool) -> Result<(Section, bool), Refused> {
    let classes = crate::stripped::read(c)?.class;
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
fn told(c: &mut Cursor, versions: Versions, cloth: bool) -> Result<(), Refused> {
    let (indices, texels, positions, colours) = (1 + 4, 4 * 4, 2 * 4, 2 * 4);
    let skin = 4 * if versions.since(FINER_WEIGHTS)? { 7 } else { 6 };
    c.skip(indices + texels + positions + colours + skin)?;
    if cloth {
        c.list(8 + 4)?;
        c.skip(2 * 4)?;
    }
    c.list(8)?;
    c.skip(if versions.since(RAYS_HEADED)? { RAYS_HEADER } else { 0 })
}
