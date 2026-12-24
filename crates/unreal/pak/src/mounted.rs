// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::{Entry, Extractor, Member, Pak};
use hashbrown::{DefaultHashBuilder, HashTable};
use read_at::ReadAt;
use std::collections::HashSet;
use std::hash::{BuildHasher, Hasher};
use urtext_cursor::Refused;

/// Where a pak of a folder mounts, by its name: later over earlier.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Rank(Option<u32>, String);

/// The rank of the pak file named `name`: a patch pak (`…_P.pak`) over every other, a higher patch (`…_2_P.pak`) over a
/// lower, and the rest by name, whatever its case. A folder's paks are sorted by it before they are mounted.
pub fn rank(name: &str) -> Rank {
    let name = name.to_ascii_lowercase();
    let stem = name.rsplit_once('.').map_or(&name[..], |(stem, _)| stem);
    let patch = stem.strip_suffix("_p").map(|rest| rest.rsplit_once('_').and_then(|(_, n)| n.parse().ok()).unwrap_or(0));
    Rank(patch, name)
}

/// Paks mounted over each other, each with the source it is read from: a path, compared whatever its case as the engine
/// does, is the last pak's that holds it, and gone where a later pak deletes it.
pub struct Mounted<S> {
    paks: Vec<(S, Pak)>,
    files: HashTable<Held>,
    hasher: DefaultHashBuilder,
}

struct Held {
    hash: u32,
    pak: u32,
    file: u32,
}

impl Held {
    fn path<'a, S>(&self, paks: &'a [(S, Pak)]) -> &'a str {
        paks[self.pak as usize].1.path(self.file as usize)
    }
}

impl<S> Default for Mounted<S> {
    fn default() -> Self {
        Mounted { paks: Vec::new(), files: HashTable::new(), hasher: DefaultHashBuilder::default() }
    }
}

impl<S: ReadAt> Mounted<S> {
    /// Mounts `pak`, which `source` holds, over those mounted before it.
    pub fn mount(&mut self, source: S, pak: Pak) {
        let gone: HashSet<String> = pak.deleted().map(str::to_ascii_lowercase).collect();
        if !gone.is_empty() {
            let (sizes, paks): (HashSet<usize>, _) = (gone.iter().map(String::len).collect(), &self.paks);
            let deleted = |path: &str| sizes.contains(&path.len()) && gone.contains(&path.to_ascii_lowercase());
            self.files.retain(|held| !deleted(held.path(paks)));
        }
        let n = self.paks.len() as u32;
        self.paks.push((source, pak));
        let (paks, pak) = (&self.paks, &self.paks[n as usize].1);
        self.files.reserve(pak.len(), spread);
        for (at, path) in pak.paths() {
            let held = Held { hash: hash(&self.hasher, path), pak: n, file: at as u32 };
            match self.files.find_mut(spread(&held), |other| other.hash == held.hash && other.path(paks).eq_ignore_ascii_case(path)) {
                Some(under) => *under = held,
                None => _ = self.files.insert_unique(spread(&held), held, spread),
            }
        }
    }

    /// The paths held, in no order.
    pub fn paths(&self) -> impl Iterator<Item = &str> + '_ {
        self.files.iter().map(|held| held.path(&self.paks))
    }

    /// Whether `path` is held.
    pub fn holds(&self, path: &str) -> bool {
        self.held(path).is_some()
    }

    /// The stem of every package held, its path without its extension, in the order the paks hold their objects' bytes: read in
    /// it, a disk is read forwards.
    pub fn stems(&self) -> Vec<&str> {
        let stems = self.paths().filter_map(|path| path.strip_suffix(".uasset"));
        let mut stems: Vec<(Option<(u32, u64)>, &str)> = stems.map(|stem| (self.place(&format!("{stem}.uexp")), stem)).collect();
        stems.sort_unstable();
        stems.into_iter().map(|(_, stem)| stem).collect()
    }

    /// The file at `path` into `out`, read through `extractor`; false, `out` left empty, where none is held there.
    pub fn read(&self, path: &str, extractor: &mut Extractor, out: &mut Vec<u8>) -> Result<bool, Refused> {
        out.clear();
        let Some((source, pak, entry)) = self.found(path)? else { return Ok(false) };
        extractor.read(pak, source, &entry, out)?;
        Ok(true)
    }

    /// The file at `path` as ranges `extractor` reads, a block at a time; none where none is held there.
    pub fn member<'a>(&'a self, path: &str, extractor: &'a mut Extractor) -> Result<Option<Member<'a>>, Refused> {
        Ok(self.found(path)?.map(|(source, pak, entry)| Member::new(extractor, pak, source, entry)))
    }

    fn found(&self, path: &str) -> Result<Option<(&S, &Pak, Entry)>, Refused> {
        let Some(held) = self.held(path) else { return Ok(None) };
        let (source, pak) = &self.paks[held.pak as usize];
        Ok(Some((source, pak, pak.entry(held.file as usize)?)))
    }

    fn place(&self, path: &str) -> Option<(u32, u64)> {
        let held = self.held(path)?;
        Some((held.pak, self.paks[held.pak as usize].1.entry(held.file as usize).ok()?.data()))
    }

    fn held(&self, path: &str) -> Option<&Held> {
        let hash = hash(&self.hasher, path);
        self.files.find(spread(&Held { hash, pak: 0, file: 0 }), |held| held.hash == hash && held.path(&self.paks).eq_ignore_ascii_case(path))
    }
}

fn hash(hasher: &DefaultHashBuilder, path: &str) -> u32 {
    let mut state = hasher.build_hasher();
    let mut folded = [0u8; 64];
    for part in path.as_bytes().chunks(folded.len()) {
        let folded = &mut folded[..part.len()];
        folded.copy_from_slice(part);
        folded.make_ascii_lowercase();
        state.write(folded);
    }
    state.finish() as u32
}

// The table tells entries apart by their hash's highest bits and places them by its lowest.
fn spread(held: &Held) -> u64 {
    u64::from(held.hash).wrapping_mul(0x9e37_79b9_7f4a_7c15)
}
