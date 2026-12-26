// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::bulk::Place;
use crate::versions::Versions;
use crate::{bulk, property, skeleton, Bone, Header, Object, Reference};
use urtext_cursor::{Cursor, Refused};

const MORPH_TARGETS: &str = "MorphTargets";
const COLOURED: &str = "bHasVertexColors";
const DUPLICATED: u8 = 1;
// Unreal 5.6: a slot may name an overlay's material.
const OVERLAID: i32 = 1017;
// Unreal 5.2: a weight may be of two bytes.
const FINER_WEIGHTS: i32 = 1009;
// Unreal 5.6: how a level's rays are traced begins with a header, said beside its buffers too where it is streamed apart.
const RAYS_HEADED: i32 = 1017;
pub(crate) const RAYS_HEADER: usize = 6 * 4;
// Past what an engine keeps of a mesh: levels may share a payload, and a caller walks it once for each.
const MOST_LEVELS: usize = 32;
// Far past any mesh's. A slot of a few bytes spells a name and a path told once, whose texts would multiply.
const MOST_SLOTS: usize = 4_096;

/// One section of a mesh's level of detail, a draw of its own: its material slot, its indices and, of a skeletal mesh, the
/// bones its vertices name.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Section {
    /// Its material slot, by its place among the mesh's slots. A static mesh may name one it does not have, and is drawn there in
    /// the engine's default material.
    pub slot: u16,
    /// Its first index in the level's index buffer.
    pub first: u32,
    /// How many indices it draws.
    pub count: u32,
    /// Its first vertex in the level's buffers. The indices count from the level's first already, and need it not.
    pub base_vertex: u32,
    /// How many vertices it holds.
    pub vertices: u32,
    /// The skeleton's bones its vertices' bone indices name, by their place in the skeleton; none of a static
    /// mesh.
    pub bones: Vec<u16>,
}

/// One level of detail of a mesh, skeletal or static.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Lod {
    /// Its sections, in draw order.
    pub sections: Vec<Section>,
    /// Where its buffers lie; nowhere where the cook kept none, as a server's keeps none and one for a platform that never draws it.
    pub place: Place,
    pub(crate) layout: Layout,
}

// How a level writes its buffers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Layout {
    // As a skeletal mesh does its level so many from the first; `finer` is whether they say if a weight is of two bytes, and `tail` how they end where they are of
    // Unreal 5.
    Skeletal { level: usize, finer: bool, tail: Option<Tail> },
    Static,
}

/// How a level of Unreal 5 writes what comes after its vertices' bones.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Tail {
    /// Whether its vertices have colours.
    pub(crate) coloured: bool,
    /// Whether a section of it is cloth.
    pub(crate) cloth: bool,
    /// Whether it lies in a payload, where a name is its text.
    pub(crate) paid: bool,
    /// Whether how its rays are traced begins with a header.
    pub(crate) headed: bool,
}

/// A material slot of a mesh: its name, and the package of the material it draws in.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Slot {
    /// Its name (`MI_Bangs`).
    pub name: String,
    /// The path of the package its material lies in; none where it names no imported material, or one of a package not
    /// linked yet ([`Header::unlinked`]).
    pub material: Option<String>,
}

/// A cooked `USkeletalMesh`: its material slots, its reference skeleton and its levels of detail, most
/// detailed first.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct SkeletalMesh {
    /// Its material slots, as its sections name them by place.
    pub slots: Vec<Slot>,
    /// Its reference skeleton, parents before children.
    pub skeleton: Vec<Bone>,
    /// Its levels of detail, most detailed first.
    pub lods: Vec<Lod>,
    pub(crate) morphs: Vec<i32>,
    // Its own number in its package, which its morph targets lie in.
    pub(crate) number: usize,
}

impl SkeletalMesh {
    /// The classes it is read from.
    pub const CLASSES: &[&str] = &["SkeletalMesh"];

    /// The skeletal mesh `object` is; none where it is none.
    pub fn read(object: Object) -> Result<Option<SkeletalMesh>, Refused> {
        if !object.is_a(SkeletalMesh::CLASSES) {
            return Ok(None);
        }
        let (package, export, uexp) = (object.header(), object.export(), object.package().bytes());
        let crate::header::Located { data, at, .. } = package.located(export, uexp)?;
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
        c.skip(2)?;
        for _ in 0..7 {
            package.real(&mut c)?;
        }
        let slots = slots(&mut c, package, true, package.versions.since(OVERLAID)?)?;
        let skeleton = skeleton::read(&mut c, package)?;
        if !c.bool()? {
            return Err(Refused::unsupported("a mesh not cooked"));
        }
        let count = c.count()?;
        if !(1..=MOST_LEVELS).contains(&count) {
            return Err(Refused::Layout("a mesh's level count"));
        }
        let longer = package.longer_sections();
        let mut lods = Vec::new();
        for level in 0..count {
            lods.push(lod(&mut c, package, at, level, [longer, coloured], [slots.len(), skeleton.len()])?);
        }
        Ok(Some(SkeletalMesh { slots, skeleton, lods, morphs, number: object.number() }))
    }
}

// `sourced` is whether each may say what it was named in the file it was made from, `overlaid` whether it names an overlay's
// material.
pub(crate) fn slots(c: &mut Cursor, package: &Header, sourced: bool, overlaid: bool) -> Result<Vec<Slot>, Refused> {
    let count = c.count()?;
    if count > MOST_SLOTS {
        return Err(Refused::Layout("a mesh's slot count"));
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
    c.skip(2)?;
    if c.bool()? {
        return Err(Refused::unsupported("a mesh's level cooked out"));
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
        return Err(Refused::Layout("a section's slot"));
    }
    if sections.iter().flat_map(|s| &s.bones).any(|&b| usize::from(b) >= bones) {
        return Err(Refused::Layout("a section's bone"));
    }
    c.list(2)?;
    let size = c.u32()?;
    // Unreal 5.8 keeps a level's buffers as a payload even where they lie inline, and shares its version with 5.7. What
    // comes next otherwise is the buffers, whose first bytes would be a number past any payload's.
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
        return Err(Refused::unsupported("a level streamed apart"));
    };
    let headed = package.versions.since(RAYS_HEADED)?;
    let tail = five.then_some(Tail { coloured, cloth, paid: !inlined || paid, headed });
    Ok(Lod { sections, place: buffers, layout: Layout::Skeletal { level, finer: package.versions.since(FINER_WEIGHTS)?, tail } })
}

// The section, and whether it is cloth.
fn section(c: &mut Cursor, longer: bool, five: bool) -> Result<(Section, bool), Refused> {
    let classes = {
        c.skip(1)?;
        c.u8()?
    };
    let slot = u16::try_from(c.i16()?).map_err(|_| Refused::Layout("a section's slot"))?;
    let first = c.u32()?;
    let count = c.u32()?.checked_mul(3).ok_or(Refused::Layout("a section's triangles"))?;
    c.skip(4 + 1)?;
    if longer {
        c.skip(4)?;
    }
    c.skip(if five { 4 + 4 } else { 4 })?;
    let base_vertex = c.u32()?;
    let mut cloth = 0;
    // Unreal 5 keeps a cloth's mapping for each of several levels.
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

// Passes over what a level streamed apart says of its buffers beside them, each one's element size, count and flags;
// `cloth` is whether a section of it is.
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
