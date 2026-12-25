// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use hashbrown::{DefaultHashBuilder, HashTable};
use read_at::ReadAt;
use std::collections::HashSet;
use std::hash::{BuildHasher, Hasher};
use urtext_cursor::Refused;
use urtext_iostore::Container;
use urtext_pak::Pak;

use crate::reader::{Member, Reader};

enum Layer<S> {
    Pak(S, Pak),
    Container(Vec<S>, Container),
}

impl<S> Layer<S> {
    fn path(&self, file: usize) -> &str {
        match self {
            Layer::Pak(_, pak) => pak.path(file),
            Layer::Container(_, container) => container.path(file),
        }
    }

    fn len(&self) -> usize {
        match self {
            Layer::Pak(_, pak) => pak.len(),
            Layer::Container(_, container) => container.len(),
        }
    }

    fn place(&self, file: usize) -> Option<u64> {
        match self {
            Layer::Pak(_, pak) => Some(pak.entry(file).ok()?.data()),
            Layer::Container(_, container) => container.file(file).map(|chunk| chunk.place()),
        }
    }
}

const UNLISTED: Refused = Refused::Layout("a file number");

/// Paks and containers mounted over each other, each with what it is read from: a path, compared whatever its case as the
/// engine does, is the last one's that holds it, and gone where a later pak deletes it.
pub struct Mounted<S> {
    layers: Vec<Layer<S>>,
    files: HashTable<Held>,
    hasher: DefaultHashBuilder,
}

struct Held {
    hash: u32,
    layer: u32,
    file: u32,
}

impl Held {
    fn path<'a, S>(&self, layers: &'a [Layer<S>]) -> &'a str {
        layers[self.layer as usize].path(self.file as usize)
    }
}

impl<S> Default for Mounted<S> {
    fn default() -> Self {
        Mounted { layers: Vec::new(), files: HashTable::new(), hasher: DefaultHashBuilder::default() }
    }
}

impl<S: ReadAt> Mounted<S> {
    /// Mounts `pak`, which `source` holds, over those mounted before it.
    pub fn mount(&mut self, source: S, pak: Pak) {
        let gone: HashSet<String> = pak.deleted().map(str::to_ascii_lowercase).collect();
        if !gone.is_empty() {
            let (sizes, layers): (HashSet<usize>, _) = (gone.iter().map(String::len).collect(), &self.layers);
            let deleted = |path: &str| sizes.contains(&path.len()) && gone.contains(&path.to_ascii_lowercase());
            self.files.retain(|held| !deleted(held.path(layers)));
        }
        self.over(Layer::Pak(source, pak));
    }

    /// Mounts `container`, whose `.ucas` files are `parts` in order, over those mounted before it.
    pub fn mount_container(&mut self, parts: Vec<S>, container: Container) {
        self.over(Layer::Container(parts, container));
    }

    fn over(&mut self, layer: Layer<S>) {
        let n = self.layers.len() as u32;
        self.layers.push(layer);
        let (layers, layer) = (&self.layers, &self.layers[n as usize]);
        self.files.reserve(layer.len(), spread);
        for at in 0..layer.len() {
            let path = layer.path(at);
            let held = Held { hash: hash(&self.hasher, path), layer: n, file: at as u32 };
            match self.files.find_mut(spread(&held), |other| other.hash == held.hash && other.path(layers).eq_ignore_ascii_case(path)) {
                Some(under) => *under = held,
                None => _ = self.files.insert_unique(spread(&held), held, spread),
            }
        }
    }

    /// The paths held, in no order.
    pub fn paths(&self) -> impl Iterator<Item = &str> + '_ {
        self.files.iter().map(|held| held.path(&self.layers))
    }

    /// Whether `path` is held.
    pub fn holds(&self, path: &str) -> bool {
        self.held(path).is_some()
    }

    /// The stem of every package held, its path without its extension, in the order their objects'
    /// bytes lie in: read in it, a disk is read forwards.
    pub fn stems(&self) -> Vec<&str> {
        let stems = self.paths().filter_map(|path| path.strip_suffix(".uasset"));
        let mut stems: Vec<(Option<(u32, u64)>, &str)> = stems.map(|stem| (self.place(&format!("{stem}.uexp")).or_else(|| self.place(&format!("{stem}.uasset"))), stem)).collect();
        stems.sort_unstable();
        stems.into_iter().map(|(_, stem)| stem).collect()
    }

    /// The file at `path` into `out`, read through `reader`; false, `out` left empty, where none is held there.
    pub fn read(&self, path: &str, reader: &mut Reader, out: &mut Vec<u8>) -> Result<bool, Refused> {
        let read = match self.held(path) {
            Some(held) => self.fill(held, reader, out).map(|()| true),
            None => Ok(false),
        };
        // What it held is left there to be written over, as clearing it first would cost as much again.
        if read != Ok(true) {
            out.clear();
        }
        read
    }

    fn fill(&self, held: &Held, reader: &mut Reader, out: &mut Vec<u8>) -> Result<(), Refused> {
        match &self.layers[held.layer as usize] {
            Layer::Pak(source, pak) => reader.paks.read(pak, source, &pak.entry(held.file as usize)?, out),
            Layer::Container(parts, container) => reader.containers.read(parts, container.file(held.file as usize).ok_or(UNLISTED)?, out),
        }
    }

    /// The file at `path` as ranges `reader` reads, a block at a time; none where none is held there.
    pub fn member<'a>(&'a self, path: &str, reader: &'a mut Reader) -> Result<Option<Member<'a, S>>, Refused> {
        let Some(held) = self.held(path) else { return Ok(None) };
        Ok(Some(match &self.layers[held.layer as usize] {
            Layer::Pak(source, pak) => Member::Pak(urtext_pak::Member::new(&mut reader.paks, pak, source, pak.entry(held.file as usize)?)),
            Layer::Container(parts, container) => Member::Container(urtext_iostore::Member::new(&mut reader.containers, parts, container.file(held.file as usize).ok_or(UNLISTED)?)),
        }))
    }

    fn place(&self, path: &str) -> Option<(u32, u64)> {
        let held = self.held(path)?;
        Some((held.layer, self.layers[held.layer as usize].place(held.file as usize)?))
    }

    fn held(&self, path: &str) -> Option<&Held> {
        let hash = hash(&self.hasher, path);
        self.files.find(spread(&Held { hash, layer: 0, file: 0 }), |held| held.hash == hash && held.path(&self.layers).eq_ignore_ascii_case(path))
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
