// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;

use crate::package::FIVE;
use crate::{property, Export, Package, Reference, SkeletalMesh};
use urtext_cursor::{Cursor, Refused};

const DELTA: usize = 28;
// Unreal 5.4 and 5.6: one after each names the file it was made from, and one after that may be packed. Neither release
// after them is told from them by a package that states no version.
const UNSOURCED: i32 = 1012;
const UNPACKED: i32 = 1017;

/// A shape a mesh's vertices move to: its name, and what it moves at each level.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct MorphTarget {
    /// Its name (`E_Close`).
    pub name: String,
    /// How many vertices it moves at each level it holds, the first level first.
    pub entries: Vec<u32>,
    /// The first level's sections it moves, by place; one the level does not hold moves nothing drawn.
    pub sections: Vec<i32>,
    /// How far it moves each vertex of the first level, where the walk was asked to keep it; none otherwise, and where the
    /// cook kept that for the GPU alone, as Unreal 5's does for a computer.
    pub moved: Option<Vec<(u32, [f32; 3])>>,
}

impl SkeletalMesh {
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

// How an engine writes a morph target: Unreal 5's own way, the file it was made from after each level, and its movement
// packed after them all.
#[derive(Clone, Copy)]
struct Form {
    five: bool,
    sourced: bool,
    packed: bool,
}

fn forms(engine: i32, guessed: bool) -> &'static [Form] {
    const FORMS: [Form; 4] = [Form { five: false, sourced: false, packed: false }, Form { five: true, sourced: false, packed: false }, Form { five: true, sourced: true, packed: false }, Form { five: true, sourced: true, packed: true }];
    match () {
        () if engine < FIVE => &FORMS[..1],
        () if engine == UNSOURCED && guessed => &FORMS[1..3],
        () if engine <= UNSOURCED => &FORMS[1..2],
        () if engine == UNPACKED && guessed => &FORMS[2..],
        () if engine <= UNPACKED => &FORMS[2..3],
        () => &FORMS[3..],
    }
}

fn morph_target(package: &Package, export: &Export, uexp: &[u8], moved: bool) -> Result<(MorphTarget, bool), Refused> {
    let mut c = Cursor::new(package.data(export, uexp)?);
    property::object(&mut c, package, export)?;
    c.skip(2)?;
    let name = package.spelled(export.name).into_owned();
    match forms(package.released()?, package.guessed) {
        &[form] => levels(&mut c, name, form, moved),
        // It ends where its object does in its own form alone, but for one of no levels, alike in several. Where it is spoilt
        // past its first level it ends so in none, and that level stands if every form reads it alike.
        forms => {
            let read: Vec<_> = forms.iter().filter_map(|&form| {
                let mut c = c.clone();
                let (target, further) = levels(&mut c, name.clone(), form, moved).ok()?;
                Some((target, further && c.left() == 0))
            }).collect();
            let whole = read.iter().any(|&(_, whole)| whole);
            let mut read = read.into_iter().filter(|read| read.1 == whole).map(|read| read.0);
            let first = read.next().ok_or(Refused::Layout("a morph target"))?;
            let alike = read.all(|other| if whole { other == first } else { other.sections == first.sections });
            if alike { Ok((first, whole)) } else { Err(Refused::Layout("a morph target")) }
        }
    }
}

// The target, and whether every level past its first reads.
fn levels(c: &mut Cursor, name: String, form: Form, moved: bool) -> Result<(MorphTarget, bool), Refused> {
    let cooked = form.packed && c.bool()?;
    let count = c.count()?;
    let mut target = MorphTarget { name, entries: Vec::new(), sections: Vec::new(), moved: None };
    if count != 0 {
        level(c, form, moved, &mut target)?;
    }
    let mut far = MorphTarget { name: String::new(), entries: Vec::new(), sections: Vec::new(), moved: None };
    let further = (1..count).try_for_each(|_| level(c, form, false, &mut far)).and_then(|()| if cooked && c.bool()? { packed(c) } else { Ok(()) });
    target.entries.append(&mut far.entries);
    Ok((target, further.is_ok()))
}

fn level(c: &mut Cursor, form: Form, moved: bool, target: &mut MorphTarget) -> Result<(), Refused> {
    // Whether the cook kept no more than how many it moves.
    let stripped = form.five && c.bool()?;
    let deltas = if stripped { c.u32()? as usize } else { c.count()? };
    let held = c.take(if stripped { 0 } else { deltas.checked_mul(DELTA).ok_or(Refused::Short)? })?;
    let word = |delta: &[u8; DELTA], at: usize| [delta[at], delta[at + 1], delta[at + 2], delta[at + 3]];
    let held = held.as_chunks::<DELTA>().0.iter().map(|delta| (u32::from_le_bytes(word(delta, 24)), [0, 4, 8].map(|at| f32::from_le_bytes(word(delta, at)))));
    target.moved = (moved && !stripped).then(|| held.collect());
    c.skip(4)?;
    for _ in 0..c.count()? {
        target.sections.push(c.i32()?);
    }
    c.skip(4)?;
    if form.sourced {
        c.fstring()?;
    }
    target.entries.push(u32::try_from(deltas).map_err(|_| Refused::Layout("a morph target's deltas"))?);
    Ok(())
}

fn packed(c: &mut Cursor) -> Result<(), Refused> {
    for _ in 0..c.count()? {
        c.list(4 * 3 + 1 + 3 + 3 + 4 + 12 + 12)?;
        c.list(4)?;
        c.skip(4 + 4)?;
    }
    Ok(())
}
