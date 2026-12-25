// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;

use crate::bulk::Place;
use crate::{property, skeleton, Bone, Export, Package, Payloads, Reference};
use urtext_cursor::{Cursor, Refused};

const MORPH_DELTA: usize = 28;
const MORPH_TARGETS: &str = "MorphTargets";
const DUPLICATED: u8 = 1;
const MOST_INFLUENCES: u32 = 12;

/// One section of a mesh's level of detail, a draw of its own: its material slot, its indices and the bones its
/// vertices name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Section {
    /// Its material slot, by its place among the mesh's slots.
    pub slot: u16,
    /// Its first index in the level's index buffer.
    pub first: u32,
    /// How many indices it draws.
    pub count: u32,
    /// Its first vertex in the level's buffers.
    pub base_vertex: u32,
    /// How many vertices it holds.
    pub vertices: u32,
    /// The skeleton's bones its vertices' bone indices name, by their place in the skeleton.
    pub bones: Vec<u16>,
}

/// One level of detail of a mesh: its sections, with where its buffers lie.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lod {
    /// Its sections, in draw order.
    pub sections: Vec<Section>,
    buffers: Place,
}

/// A material slot of a mesh: its name, and the package of the material it draws in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Slot {
    /// Its name (`MI_Bangs`).
    pub name: String,
    /// The path of the package its material lies in; none where it names no imported material.
    pub material: Option<String>,
}

/// A cooked `USkeletalMesh`: its material slots, its reference skeleton and its levels of detail, most
/// detailed first.
#[derive(Clone, Debug, PartialEq)]
pub struct SkeletalMesh {
    /// Its material slots, as its sections name them by place.
    pub slots: Vec<Slot>,
    /// Its reference skeleton, parents before children.
    pub skeleton: Vec<Bone>,
    /// Its levels of detail, most detailed first.
    pub lods: Vec<Lod>,
    morphs: Vec<i32>,
}

/// A shape a mesh's vertices move to: its name, and what it moves at each level.
#[derive(Clone, Debug, PartialEq)]
pub struct MorphTarget {
    /// Its name (`E_Close`).
    pub name: String,
    /// How many vertices it moves at each level it holds, the first level first.
    pub entries: Vec<u32>,
    /// The first level's sections it moves, by place; one the level does not hold moves nothing drawn.
    pub sections: Vec<i32>,
    /// How far it moves each vertex of the first level, where the walk was asked to keep it: none otherwise.
    pub moved: Vec<(u32, [f32; 3])>,
}

/// A bone moving a vertex.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Influence {
    /// Its place in its section's bone list.
    pub local: u16,
    /// The skeleton's bone.
    pub bone: u16,
    /// Its weight out of 255.
    pub weight: u8,
}

impl Influence {
    /// Its weight out of 1.
    pub fn share(self) -> f64 {
        f64::from(self.weight) / 255.0
    }
}

/// A level's buffers as the GPU reads them, each section's vertices among them.
#[derive(Debug)]
pub struct Buffers<'a> {
    index: u8,
    indices: &'a [u8],
    positions: &'a [u8],
    influences: usize,
    wide: bool,
    weights: &'a [u8],
}

impl<'a> Buffers<'a> {
    /// The bytes of one index, 2 or 4.
    pub fn index(&self) -> u8 {
        self.index
    }

    /// Its indices.
    pub fn indices(&self) -> &'a [u8] {
        self.indices
    }

    /// Its positions, three floats a vertex.
    pub fn positions(&self) -> &'a [u8] {
        self.positions
    }

    /// How many vertices it holds.
    pub fn vertices(&self) -> u32 {
        (self.positions.len() / 12) as u32
    }

    /// The bones moving vertex `vertex` of `section`, those of no weight left out; none where the vertex is not in its
    /// buffers.
    pub fn influences<'s>(&'s self, section: &'s Section, vertex: u32) -> impl Iterator<Item = Influence> + 's {
        let (per, index) = (self.influences, if self.wide { 2 } else { 1 });
        let at = vertex as usize * per * (index + 1);
        let skin = self.weights.get(at..at + per * (index + 1)).unwrap_or_default();
        let (bones, weights) = skin.split_at(skin.len() / (index + 1) * index);
        let local = move |k: usize| if index == 2 { u16::from_le_bytes([bones[2 * k], bones[2 * k + 1]]) } else { u16::from(bones[k]) };
        (0..weights.len()).filter(move |&k| weights[k] > 0).filter_map(move |k| Some(Influence { local: local(k), bone: *section.bones.get(usize::from(local(k)))?, weight: weights[k] }))
    }
}

impl SkeletalMesh {
    /// The skeletal mesh `package` exports; none where it exports none.
    pub fn read(package: &Package, uexp: &[u8]) -> Result<Option<SkeletalMesh>, Refused> {
        let Some(export) = package.exported("SkeletalMesh") else { return Ok(None) };
        package.four()?;
        let crate::package::Located { data, at, .. } = package.located(export, uexp)?;
        let mut c = Cursor::new(data);
        let mut morphs = Vec::new();
        property::tagged(&mut c, package, export, |tag| {
            if tag.is(package, MORPH_TARGETS) {
                morphs = tag.objects().unwrap_or_default();
            }
            Ok(())
        })?;
        c.skip(2 + 28)?;
        let mut slots = Vec::new();
        for _ in 0..c.count()? {
            let material = match package.reference(c.i32()?) {
                Some(Reference::Imported { package, .. }) => Some(package),
                _ => None,
            };
            let name = package.name(&mut c)?;
            slots.push(Slot { name: package.spelled(name), material });
            if c.bool()? {
                c.skip(8)?;
            }
            c.skip(4 + 4 + 16)?;
        }
        let skeleton = skeleton::read(&mut c, package)?;
        if !c.bool()? {
            return Err(Refused::Layout("a mesh not cooked"));
        }
        let count = c.count()?;
        if count == 0 {
            return Err(Refused::Layout("a mesh with no level"));
        }
        let longer = package.departures().longer_sections.as_deref().is_some_and(|mark| package.holds(mark));
        let mut lods = Vec::new();
        for _ in 0..count {
            lods.push(lod(&mut c, at, longer, slots.len(), skeleton.len())?);
        }
        Ok(Some(SkeletalMesh { slots, skeleton, lods, morphs }))
    }

    /// How many of `package`'s morph targets move each section of its first level, in section order, one the level
    /// does not hold counting nowhere; and the targets in the order the mesh lists them, the order the engine's
    /// morph pass holds its keys in: none where the list, or a listed target past its first level, does not read. Where
    /// `moved`, each target keeps how far it moves each vertex of the first level.
    pub fn morphs(&self, package: &Package, uexp: &[u8], moved: bool) -> Result<(Vec<u32>, Vec<MorphTarget>), Refused> {
        let mut keys = vec![0u32; self.lods[0].sections.len()];
        let (mut whole, mut left) = (BTreeMap::new(), uexp.len());
        for (at, export) in package.exports().iter().enumerate().filter(|(_, e)| !e.is_default() && package.class(e) == Some("MorphTarget")) {
            let own = package.data(export, uexp)?.len();
            left = left.checked_sub(own).ok_or(Refused::Layout("morph targets lying over each other"))?;
            let (target, further) = morph_target(package, export, uexp, moved)?;
            for &section in &target.sections {
                if let Some(key) = usize::try_from(section).ok().and_then(|at| keys.get_mut(at)) {
                    *key += 1;
                }
            }
            if further {
                whole.insert(at, target);
            }
        }
        let listed = |&object: &i32| match package.reference(object) {
            Some(Reference::Exported(at)) => whole.remove(&at),
            _ => None,
        };
        Ok((keys, self.morphs.iter().map(listed).collect::<Option<Vec<MorphTarget>>>().unwrap_or_default()))
    }
}

fn morph_target(package: &Package, export: &Export, uexp: &[u8], moved: bool) -> Result<(MorphTarget, bool), Refused> {
    let data = package.data(export, uexp)?;
    let mut c = Cursor::new(data);
    property::object(&mut c, package, export)?;
    c.skip(2)?;
    let levels = c.count()?;
    let mut target = MorphTarget { name: package.spelled(export.name), entries: Vec::new(), sections: Vec::new(), moved: Vec::new() };
    if levels != 0 {
        let moved = moved.then_some(&mut target.moved);
        target.entries.push(morph_level(&mut c, &mut target.sections, moved)?);
    }
    let mut far = Vec::new();
    let further = (1..levels).try_for_each(|_| {
        c.skip(4)?;
        target.entries.push(morph_level(&mut c, &mut far, None)?);
        Ok::<(), Refused>(())
    });
    Ok((target, further.is_ok()))
}

fn morph_level(c: &mut Cursor, sections: &mut Vec<i32>, moved: Option<&mut Vec<(u32, [f32; 3])>>) -> Result<u32, Refused> {
    let deltas = c.count()?;
    let held = c.take(deltas.checked_mul(MORPH_DELTA).ok_or(Refused::Short)?)?;
    if let Some(moved) = moved {
        let word = |delta: &[u8; MORPH_DELTA], at: usize| [delta[at], delta[at + 1], delta[at + 2], delta[at + 3]];
        moved.extend(held.as_chunks::<MORPH_DELTA>().0.iter().map(|delta| (u32::from_le_bytes(word(delta, 24)), [0, 4, 8].map(|at| f32::from_le_bytes(word(delta, at))))));
    }
    c.skip(4)?;
    for _ in 0..c.count()? {
        sections.push(c.i32()?);
    }
    u32::try_from(deltas).map_err(|_| Refused::Layout("a morph target's deltas"))
}

impl Lod {
    /// Its buffers, read from `payloads`; none where the file they lie in is not there, refused where a section's
    /// vertices lie past them.
    pub fn buffers<'p>(&self, payloads: &Payloads<'p>) -> Result<Option<Buffers<'p>>, Refused> {
        let Some(bytes) = payloads.at(self.buffers)? else { return Ok(None) };
        let mut c = Cursor::new(bytes);
        c.skip(2)?;
        let index = c.u8()?;
        let indices = array(&mut c, usize::from(index))?;
        c.skip(4 + 4)?;
        let positions = array(&mut c, 12)?;
        c.skip(2)?;
        let channels = c.u32()?;
        c.skip(4 + 4 + 4)?;
        array(&mut c, 0)?;
        array(&mut c, 0)?;
        c.skip(2)?;
        if c.bool()? {
            return Err(Refused::Layout("a skin of varying influences"));
        }
        let influences = c.u32()?;
        c.skip(4)?;
        let vertices = c.u32()?;
        let wide = c.bool()?;
        let weights = array(&mut c, 1)?;
        let per = influences as usize * if wide { 3 } else { 2 };
        let held = Some(vertices as usize);
        let fits = positions.len().checked_div(12) == held && weights.len().checked_div(per) == held && weights.len() % per == 0;
        let within = self.sections.iter().all(|s| s.base_vertex.checked_add(s.vertices).is_some_and(|end| end <= vertices));
        if !(1..=MOST_INFLUENCES).contains(&influences) || !fits || !within || channels == 0 || !matches!(index, 2 | 4) {
            return Err(Refused::Layout("a level's buffers"));
        }
        Ok(Some(Buffers { index, indices, positions, influences: influences as usize, wide, weights }))
    }
}

fn lod(c: &mut Cursor, at: u64, longer: bool, slots: usize, bones: usize) -> Result<Lod, Refused> {
    c.skip(2)?;
    if c.bool()? {
        return Err(Refused::Layout("a level cooked out"));
    }
    let inlined = c.bool()?;
    let required = c.count()?;
    c.skip(required.checked_mul(2).ok_or(Refused::Short)?)?;
    let mut sections = Vec::new();
    for _ in 0..c.count()? {
        sections.push(section(c, longer)?);
    }
    if sections.iter().any(|s| usize::from(s.slot) >= slots) {
        return Err(Refused::Layout("a section's slot"));
    }
    if sections.iter().flat_map(|s| &s.bones).any(|&b| usize::from(b) >= bones) {
        return Err(Refused::Layout("a section's bone"));
    }
    let active = c.count()?;
    c.skip(active.checked_mul(2).ok_or(Refused::Short)?)?;
    let size = c.u32()?;
    if !inlined {
        return Err(Refused::Layout("a level streamed apart"));
    }
    let buffers = Place::Uexp(at + c.at() as u64, u64::from(size));
    c.skip(size as usize)?;
    Ok(Lod { sections, buffers })
}

fn section(c: &mut Cursor, longer: bool) -> Result<Section, Refused> {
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
    c.skip(4)?;
    let base_vertex = c.u32()?;
    let cloth = c.count()?;
    c.skip(cloth.checked_mul(64).ok_or(Refused::Short)?)?;
    let mut bones = Vec::new();
    for _ in 0..c.count()? {
        bones.push(c.u16()?);
    }
    let vertices = c.u32()?;
    c.skip(4 + 2 + 16 + 4)?;
    if classes & DUPLICATED == 0 {
        let data = c.count()?;
        c.skip(data.checked_mul(4).ok_or(Refused::Short)?)?;
        let index = c.count()?;
        c.skip(index.checked_mul(8).ok_or(Refused::Short)?)?;
    }
    c.skip(4)?;
    Ok(Section { slot, first, count, base_vertex, vertices, bones })
}

fn array<'a>(c: &mut Cursor<'a>, size: usize) -> Result<&'a [u8], Refused> {
    let stated = usize::try_from(c.i32()?).map_err(|_| Refused::Layout("an element's size"))?;
    if size != 0 && stated != size {
        return Err(Refused::Layout("an element's size"));
    }
    let n = c.count()?;
    c.take(n.checked_mul(stated).ok_or(Refused::Short)?)
}
