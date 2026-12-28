// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;

use crate::movement::{Movement, Packing};
use crate::versions::Versions;
use crate::{property, Buffers, Export, Header, Package, Reference, SkeletalMesh};
use urtext_cursor::{Cursor, Refused};
use urtext_fields::Fields;

// Unreal 5.5 is the first to name the file each level was made from, and 5.7 the first that may pack the movement.
const SOURCED: i32 = 1013;
const PACKED: i32 = 1018;

/// A morph target of a skeletal mesh: a shape that its vertices move to.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct MorphTarget<'a> {
    /// The morph target's name (`E_Close`).
    pub name: String,
    /// The number of vertices it moves at each level of detail that it has, most detailed level first.
    pub entries: Vec<u32>,
    /// The indices of the first level's sections that it moves. One past the last section moves nothing.
    pub sections: Vec<i32>,
    /// How far it moves the vertices of the level whose buffers were given to [`SkeletalMesh::morphs`]. `None` if no
    /// buffers were given, if the cook kept no movement, or if it packed the movement in an unknown way.
    pub moved: Option<Movement<'a>>,
}

/// The morph targets of a skeletal mesh.
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct Morphs<'a> {
    /// The number of morph targets that move each section of the first level, in section order.
    pub moving: Vec<u32>,
    /// The morph targets, in the order the mesh lists them, which is also their order in the engine's morph pass. Empty
    /// if the list does not read, or if a listed target does not read past its first level.
    pub targets: Vec<MorphTarget<'a>>,
}

impl SkeletalMesh {
    /// Reads the mesh's morph targets from `package`, the package the mesh was read from.
    ///
    /// If `moved`, the buffers of one of the mesh's levels, is given, [`MorphTarget::moved`] is read for that level.
    /// The movement comes from the target or, if the cook packed it for the GPU, from the buffers, slightly rounded.
    /// The call then fails if packed movement does not read, moves more vertices than its target states, or moves one
    /// that the level does not have. Without buffers the rest still reads.
    pub fn morphs<'a>(&self, package: &Package<'a>, moved: Option<&Buffers<'a>>) -> Result<Morphs<'a>, Refused> {
        let (mesh, uexp) = (package.object(self.number).ok_or(Refused::Malformed("a skeletal mesh of another package"))?, package.bytes());
        let package = package.header();
        let mut keys = vec![0u32; self.lods[0].sections.len()];
        let mut whole = BTreeMap::new();
        let asked = match moved {
            Some(buffers) => Some((buffers.level().ok_or(Refused::unsupported("a morph target over a static mesh's buffers"))?, buffers.vertex_count())),
            None => None,
        };
        for held in mesh.inner().filter(|object| object.is_a(&["MorphTarget"])) {
            let (target, further) = morph_target(package, held.export(), uexp, asked)?;
            for &section in &target.sections {
                if let Some(key) = usize::try_from(section).ok().and_then(|at| keys.get_mut(at)) {
                    *key += 1;
                }
            }
            if further {
                whole.insert(held.number(), target);
            }
        }
        let listed = |&object: &i32| match package.reference(object) {
            Some(Reference::Exported(at)) => whole.remove(&at),
            _ => None,
        };
        let mut targets = self.morphs.iter().map(listed).collect::<Option<Vec<MorphTarget>>>().unwrap_or_default();
        if let Some(buffers) = moved {
            from_card(&mut targets, buffers)?;
        }
        // Packing leaves out what rounds to zero and adds nothing.
        let more = |target: &MorphTarget, level: usize| target.moved.is_some_and(|moved| moved.len() > target.entries.get(level).map_or(0, |&moves| moves as usize));
        if asked.is_some_and(|(level, _)| targets.iter().any(|target| more(target, level))) {
            return Err(Refused::Malformed("a morph target's vertices"));
        }
        Ok(Morphs { moving: keys, targets })
    }
}

fn from_card<'a>(targets: &mut [MorphTarget<'a>], buffers: &Buffers<'a>) -> Result<(), Refused> {
    if targets.iter().all(|target| target.moved.is_some()) {
        return Ok(());
    }
    let Some(packed) = buffers.packed(targets.len())? else { return Ok(()) };
    for (at, target) in targets.iter_mut().enumerate().filter(|(_, target)| target.moved.is_none()) {
        target.moved = Some(packed.movement(at, buffers.vertex_count())?);
    }
    Ok(())
}

// How an engine writes a morph target: in Unreal 5's layout, with the source file after each level, and with the
// movement packed after all levels.
#[derive(Clone, Copy)]
struct Form {
    five: bool,
    sourced: bool,
    packed: bool,
}

fn forms(versions: Versions) -> &'static [Form] {
    const FORMS: [Form; 4] = [Form { five: false, sourced: false, packed: false }, Form { five: true, sourced: false, packed: false }, Form { five: true, sourced: true, packed: false }, Form { five: true, sourced: true, packed: true }];
    &FORMS[versions.passed(&[Versions::FIVE, SOURCED, PACKED])]
}

// `asked` is the level whose movement is kept, and its vertex count.
fn morph_target<'a>(package: &Header, export: &Export, uexp: &'a [u8], asked: Option<(usize, u32)>) -> Result<(MorphTarget<'a>, bool), Refused> {
    let mut c = Cursor::new(package.data(export, uexp)?);
    property::object(&mut c, package, export)?;
    c.skip(crate::stripped::SIZE)?;
    let name = package.spelled(export.name).into_owned();
    match forms(package.versions) {
        &[form] => levels(&mut c, name, form, asked),
        // Only the right form ends where the object does, but a target without levels reads alike in several. A damaged
        // one ends there in none: its first level is taken if every form reads the same sections from it.
        forms => {
            let read: Vec<_> = forms.iter().filter_map(|&form| {
                let mut c = c.clone();
                let (target, further) = levels(&mut c, name.clone(), form, asked).ok()?;
                Some((target, further && c.left() == 0))
            }).collect();
            let whole = read.iter().any(|&(_, whole)| whole);
            let mut read = read.into_iter().filter(|read| read.1 == whole).map(|read| read.0);
            let first = read.next().ok_or(Refused::Malformed("a morph target"))?;
            let alike = read.all(|other| if whole { other == first } else { other.sections == first.sections });
            if alike { Ok((first, whole)) } else { Err(Refused::Malformed("a morph target")) }
        }
    }
}

// Also returns whether every level past the first reads.
fn levels<'a>(c: &mut Cursor<'a>, name: String, form: Form, asked: Option<(usize, u32)>) -> Result<(MorphTarget<'a>, bool), Refused> {
    let cooked = form.packed && c.bool()?;
    let count = c.count()?;
    let mut target = MorphTarget { name, entries: Vec::new(), sections: Vec::new(), moved: None };
    target.moved = asked.filter(|asked| asked.0 >= count).map(|_| Movement::NONE);
    let kept = |level: usize| asked.filter(|asked| asked.0 == level).map(|asked| asked.1);
    if count != 0 {
        let first = level(c, form, kept(0))?;
        target.entries.push(first.moves);
        target.sections = first.sections;
        target.moved = target.moved.or(first.moved);
    }
    let mut packing = None;
    let mut further = || {
        for n in 1..count {
            let further = level(c, form, kept(n))?;
            target.entries.push(further.moves);
            target.moved = target.moved.or(further.moved);
        }
        if cooked && c.bool()? {
            for n in 0..c.count()? {
                let held = Packing::read(c)?;
                packing = packing.or(kept(n).zip(Some(held)));
            }
        }
        Ok::<_, Refused>(())
    };
    let further = further().is_ok();
    if let (None, Some((vertices, packing))) = (target.moved, packing) {
        target.moved = packing.movement(vertices)?;
    }
    Ok((target, further))
}

struct Level<'a> {
    moves: u32,
    sections: Vec<i32>,
    moved: Option<Movement<'a>>,
}

// `kept` is the level's vertex count, if its movement is asked for.
fn level<'a>(c: &mut Cursor<'a>, form: Form, kept: Option<u32>) -> Result<Level<'a>, Refused> {
    // The cook may keep only the number of vertices moved.
    let stripped = form.five && c.bool()?;
    let moves = c.u32()?;
    let moved = Movement::whole(c, if stripped { 0 } else { moves as usize }, kept)?;
    let moved = moved.filter(|_| !stripped);
    c.skip(4)?;
    let sections = (0..c.count()?).map(|_| c.i32()).collect::<Result<_, _>>()?;
    c.skip(4)?;
    if form.sourced {
        c.fstring()?;
    }
    Ok(Level { moves, sections, moved })
}
