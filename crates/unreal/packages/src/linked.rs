// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::reference::Reference;
use crate::scripts::Scripts;
use std::borrow::Cow;
use std::collections::HashMap;
use urtext_ids::{hashed, PackageId};

// An imported object's id: 2 bits of kind, 30 for the place of its package in the list, and 32 for that of its hash.
const KIND: u32 = 62;
const HASH: u32 = 32;
const SCRIPT: u64 = 1;
const PACKAGE: u64 = 2;
const ANY: u32 = u32::MAX;

#[derive(Default)]
pub(crate) struct Links<'a> {
    scripts: Option<&'a Scripts>,
    // The hashes that imports name an object by. `None` in Unreal 4, whose import is itself the hash of a path.
    hashes: Option<Vec<u64>>,
    // The imported packages, each once. The file's list may repeat one, so `listed` maps each of its entries to them.
    packages: Vec<Link>,
    listed: Vec<u32>,
    numbered: HashMap<PackageId, u32>,
    // By package, the hash it exports each object by, and the import. Unreal 4's imports all go under `ANY`.
    wanted: Option<HashMap<u32, Vec<(u64, u64)>>>,
    found: HashMap<u64, u32>,
    told: Vec<Told>,
}

struct Link {
    id: PackageId,
    path: Option<String>,
    linked: bool,
}

struct Told {
    package: u32,
    class: Option<String>,
    name: String,
}

impl<'a> Links<'a> {
    pub(crate) fn new(scripts: Option<&'a Scripts>, hashes: Option<Vec<u64>>) -> Links<'a> {
        Links { scripts, hashes, ..Links::default() }
    }

    pub(crate) fn list(&mut self, id: PackageId, path: Option<String>) {
        let next = self.packages.len() as u32;
        let at = *self.numbered.entry(id).or_insert(next);
        if at == next {
            self.packages.push(Link { id, path, linked: false });
        }
        self.listed.push(at);
    }

    pub(crate) fn holds(&self, object: u64) -> bool {
        object >> KIND != PACKAGE || self.hashes.is_none() || self.parted(object).is_some_and(|(package, _)| package < self.listed.len())
    }

    pub(crate) fn unlinked(&self) -> Vec<PackageId> {
        self.packages.iter().filter(|link| !link.linked).map(|link| link.id).collect()
    }

    pub(crate) fn paths(&self) -> impl Iterator<Item = &str> {
        self.packages.iter().filter_map(|link| link.path.as_deref())
    }

    fn script(&self, object: u64) -> Option<&Scripts> {
        self.scripts.filter(|_| object >> KIND == SCRIPT)
    }

    pub(crate) fn script_package(&self, object: u64) -> Option<&str> {
        self.script(object)?.package(object)
    }

    pub(crate) fn name(&self, object: u64) -> Option<&str> {
        match self.script(object) {
            Some(scripts) => scripts.name(object),
            None => self.told(object).map(|told| &told.name[..]),
        }
    }

    pub(crate) fn reference(&self, object: u64) -> Option<Reference<'_>> {
        let known = match object >> KIND {
            SCRIPT if self.script_package(object).is_some() => return None,
            SCRIPT => self.script(object).and_then(|scripts| scripts.find(object)).map(|held| (held.class, held.package, held.name)),
            PACKAGE => self.imported(object),
            _ => return None,
        };
        Some(known.map_or(Reference::Unlinked, |(class, package, name)| Reference::Imported { class: class.map(Cow::Borrowed), package: package.into(), name: name.into() }))
    }

    fn told(&self, object: u64) -> Option<&Told> {
        self.found.get(&object).map(|&n| &self.told[n as usize])
    }

    fn imported(&self, object: u64) -> Option<(Option<&str>, &str, &str)> {
        if let Some(told) = self.told(object) {
            return Some((told.class.as_deref(), self.packages[told.package as usize].path.as_deref()?, &told.name));
        }
        // Most packages hold one object, named as the package is, so the hash of that name tells whether this is it.
        let (package, hash) = self.parted(object)?;
        let path = self.packages[*self.listed.get(package)? as usize].path.as_deref()?;
        let leaf = path.rsplit('/').next().filter(|leaf| hashed(leaf) == hash)?;
        Some((None, path, leaf))
    }

    fn parted(&self, object: u64) -> Option<(usize, u64)> {
        let hash = *self.hashes.as_ref()?.get(object as u32 as usize)?;
        Some(((object << (64 - KIND) >> (64 - KIND + HASH)) as usize, hash))
    }

    fn sorted(&self, imports: impl Iterator<Item = u64>) -> HashMap<u32, Vec<(u64, u64)>> {
        let mut wanted: HashMap<u32, Vec<(u64, u64)>> = HashMap::new();
        for object in imports.filter(|object| object >> KIND == PACKAGE) {
            let (package, public) = match self.parted(object) {
                _ if self.hashes.is_none() => (ANY, object),
                Some((from, hash)) if from < self.listed.len() => (self.listed[from], hash),
                _ => continue,
            };
            wanted.entry(package).or_default().push((public, object));
        }
        for objects in wanted.values_mut() {
            objects.sort_unstable();
            objects.dedup();
        }
        wanted
    }

    // `exports` are those of the package, each with the hash that others import it by, and `told` gives an export's class and
    // name.
    pub(crate) fn link<'h, T>(&mut self, id: PackageId, path: Option<&str>, exports: impl Iterator<Item = (u64, T)>, told: &dyn Fn(T) -> (Option<&'h str>, Cow<'h, str>), imports: impl Iterator<Item = u64>) {
        let Some(&package) = self.numbered.get(&id) else { return };
        if self.wanted.is_none() {
            self.wanted = Some(self.sorted(imports));
        }
        let link = &mut self.packages[package as usize];
        link.linked = true;
        link.path = link.path.take().or_else(|| path.map(str::to_string));
        let of = if self.hashes.is_none() { ANY } else { package };
        let Some(wanted) = self.wanted.as_ref().and_then(|wanted| wanted.get(&of)) else { return };
        for (public, export) in exports {
            let from = wanted.partition_point(|&(wanted, _)| wanted < public);
            let mut objects = wanted[from..].iter().take_while(|&&(wanted, _)| wanted == public).peekable();
            // If two exports have the same hash, the first one is taken.
            if objects.peek().is_none_or(|(_, object)| self.found.contains_key(object)) {
                continue;
            }
            let at = self.told.len() as u32;
            objects.for_each(|&(_, object)| _ = self.found.insert(object, at));
            let (class, name) = told(export);
            self.told.push(Told { package, class: class.map(str::to_string), name: name.into_owned() });
        }
    }
}
