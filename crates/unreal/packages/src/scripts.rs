// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt;
use crate::batch::{batch, run};
use crate::header::spell;
use std::borrow::Cow;
use urtext_cursor::{Cursor, Refused};

const ENTRY: usize = 32;
const NOWHERE: u64 = u64::MAX;
const DEEPEST: usize = 64;
// The high bits mark a name as one of the global names.
const GLOBAL: u32 = 0x3fff_ffff;

/// The engine's own objects (its classes, structs and default objects), by the hash that packages of containers import
/// each by. The game's `global` container holds them for all other containers.
#[derive(Default)]
pub struct Scripts {
    names: Vec<String>,
    objects: Vec<Object>,
}

impl fmt::Debug for Scripts {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Scripts").field("len", &self.len()).finish_non_exhaustive()
    }
}

struct Object {
    id: u64,
    outer: u64,
    class: u64,
    name: u32,
}

pub(crate) struct Script<'a> {
    pub(crate) class: Option<&'a str>,
    pub(crate) package: &'a str,
    pub(crate) name: &'a str,
}

impl Scripts {
    /// Reads Unreal 5's chunk of script objects.
    pub fn read(chunk: &[u8]) -> Result<Scripts, Refused> {
        let mut c = Cursor::new(chunk);
        let names = batch(&mut c)?;
        Scripts::listed(&names, c)
    }

    /// Reads Unreal 4's two chunks: the names all packages share, and the objects the engine loads first (`load`).
    pub fn read_apart(names: &[u8], load: &[u8]) -> Result<Scripts, Refused> {
        Scripts::listed(&run(names)?, Cursor::new(load))
    }

    fn listed(texts: &[Cow<str>], mut c: Cursor) -> Result<Scripts, Refused> {
        let count = c.i32()?;
        let count = usize::try_from(count).ok().filter(|&n| n <= c.left() / ENTRY).ok_or(Refused::Malformed("a count"))?;
        let mut names: Vec<String> = texts.iter().map(|text| text.to_string()).collect();
        // A name is copied for each number used with it, so a few bytes could ask for much. No engine's objects need
        // more.
        let mut most = 1024 + ENTRY * count;
        let mut objects = Vec::with_capacity(count);
        for _ in 0..count {
            let (at, number) = ((c.u32()? & GLOBAL) as usize, c.u32()?);
            let text = texts.get(at).ok_or(Refused::Malformed("a name"))?;
            let name = match number {
                0 => at,
                number => {
                    most = most.checked_sub(text.len()).ok_or(Refused::Malformed("the total size of an object's names"))?;
                    names.push(spell(text, number).into_owned());
                    names.len() - 1
                }
            };
            objects.push(Object { name: name as u32, id: c.u64()?, outer: c.u64()?, class: c.u64()? });
        }
        objects.sort_unstable_by_key(|object| object.id);
        Ok(Scripts { names, objects })
    }

    /// Returns the number of objects.
    pub fn len(&self) -> usize {
        self.objects.len()
    }

    /// Returns whether there are no objects.
    pub fn is_empty(&self) -> bool {
        self.objects.is_empty()
    }

    fn object(&self, id: u64) -> Option<&Object> {
        self.objects.binary_search_by_key(&id, |object| object.id).ok().map(|at| &self.objects[at])
    }

    pub(crate) fn name(&self, id: u64) -> Option<&str> {
        self.object(id).map(|object| &self.names[object.name as usize][..])
    }

    pub(crate) fn package(&self, id: u64) -> Option<&str> {
        self.object(id).filter(|object| object.outer == NOWHERE).map(|object| &self.names[object.name as usize][..])
    }

    pub(crate) fn find(&self, id: u64) -> Option<Script<'_>> {
        let object = self.object(id)?;
        // An object inside a class's default object names that class too, though it is not its own.
        let class = self.package(object.outer).and_then(|_| self.name(object.class));
        let mut outer = object.outer;
        for _ in 0..DEEPEST {
            if let Some(package) = self.package(outer) {
                return Some(Script { class, package, name: &self.names[object.name as usize] });
            }
            outer = self.object(outer)?.outer;
        }
        None
    }
}
