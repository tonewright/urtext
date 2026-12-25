// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use hashbrown::{DefaultHashBuilder, HashTable};
use read_at::ReadAt;
use std::collections::HashSet;
use std::hash::{BuildHasher, Hasher};
use urtext_cursor::Refused;
use urtext_iostore::{ChunkId, ChunkKind, PackageId};

use crate::archive::{Archive, Layer, Shelf};
use crate::reader::{Member, Ranged, Reader};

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
    /// Mounts `archive` over those mounted before it; one not opened holds nothing, and changes nothing.
    pub fn mount(&mut self, archive: Archive<S>) {
        let Some(layer) = archive.layer() else { return };
        let gone: HashSet<String> = match &layer {
            Layer::Pak(_, pak) => pak.deleted().map(str::to_ascii_lowercase).collect(),
            Layer::Container(_) => HashSet::new(),
        };
        if !gone.is_empty() {
            let (sizes, layers): (HashSet<usize>, _) = (gone.iter().map(String::len).collect(), &self.layers);
            let deleted = |path: &str| sizes.contains(&path.len()) && gone.contains(&path.to_ascii_lowercase());
            self.files.retain(|held| !deleted(held.path(layers)));
        }
        self.over(layer);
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

    /// The path of every file held, in the order their bytes lie in: read in it, a disk is read forwards.
    pub fn in_disk_order(&self) -> Vec<&str> {
        let place = |held: &Held| (held.layer, self.layers[held.layer as usize].place(held.file as usize), held.file);
        let mut held: Vec<_> = self.files.iter().map(place).collect();
        held.sort_unstable();
        held.into_iter().map(|(layer, _, file)| self.layers[layer as usize].path(file as usize)).collect()
    }

    /// The path of every package held, a `.uasset` or, of a level of the game's, a `.umap`, in the order their objects'
    /// bytes lie in, or near it where a patch holds a package's objects and not its header: read in it, a disk is read
    /// forwards.
    pub fn packages(&self) -> Vec<&str> {
        let mut held: Vec<(u32, u32)> = self.files.iter().map(|held| (held.layer, held.file)).collect();
        // In the order the paths lie in memory.
        held.sort_unstable();
        let mut packages: Vec<(Option<(u32, u64)>, &str)> = Vec::new();
        for (layer, file) in held {
            let held = &self.layers[layer as usize];
            let path = held.path(file as usize);
            if let Some(stem) = path.strip_suffix(".uasset").or_else(|| path.strip_suffix(".umap")) {
                packages.push((self.objects(held, layer, file as usize, stem), path));
            }
        }
        packages.sort_unstable();
        packages.into_iter().map(|(_, path)| path).collect()
    }

    // Where the objects of the package `stem` lie, whose header is file `n` of `layer`, the layer numbered so.
    fn objects(&self, layer: &Layer<S>, number: u32, n: usize, stem: &str) -> Option<(u32, u64)> {
        let whole = |path: &str| path.strip_suffix(".uexp") == Some(stem);
        // An index lists a folder's files by name, and so one beside the other.
        if let Some(beside) = [n + 1, n.wrapping_sub(1)].into_iter().find(|&beside| whole(layer.path(beside))) {
            return Some((number, layer.place(beside)?));
        }
        let place = |held: &Held| Some((held.layer, self.layers[held.layer as usize].place(held.file as usize)?));
        self.held(&format!("{stem}.uexp")).and_then(place).or_else(|| Some((number, layer.place(n)?)))
    }

    /// The id of the chunk that is the file at `path`; none where a pak holds it, or nothing does.
    pub fn chunk_of(&self, path: &str) -> Option<ChunkId> {
        let held = self.held(path)?;
        match &self.layers[held.layer as usize] {
            Layer::Pak(..) => None,
            Layer::Container(shelf) => shelf.container.file(held.file as usize).map(|chunk| chunk.id()),
        }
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
            Layer::Container(shelf) => reader.containers.read(&shelf.parts, shelf.container.file(held.file as usize).ok_or(UNLISTED)?, out),
        }
    }

    /// The chunk `id` of the last container that holds it into `out`; false, `out` left empty, where none does. A package is
    /// found by its number so, whatever its path, and so are the chunks that have none.
    pub fn chunk(&self, id: &ChunkId, reader: &mut Reader, out: &mut Vec<u8>) -> Result<bool, Refused> {
        let read = match self.holding(id) {
            Some(shelf) => reader.containers.read(&shelf.parts, shelf.container.find(id).ok_or(UNLISTED)?, out).map(|()| true),
            None => Ok(false),
        };
        if read != Ok(true) {
            out.clear();
        }
        read
    }

    /// The packages `package` imports from as the container holding it lists them, which naming what one of Unreal 5.0's to
    /// 5.2's imports takes; none where no container holds it, or the one that does lists none for it, as Unreal 4's.
    pub fn imported(&self, package: PackageId, reader: &mut Reader) -> Result<Option<Vec<PackageId>>, Refused> {
        let Some(shelf) = self.holding(&ChunkId::new(package.0, 0, ChunkKind::Package)) else { return Ok(None) };
        shelf.header(reader)?.map_or(Ok(None), |header| header.imported(package))
    }

    fn holding(&self, id: &ChunkId) -> Option<&Shelf<S>> {
        self.layers.iter().rev().find_map(|layer| match layer {
            Layer::Container(shelf) => shelf.container.find(id).map(|_| shelf),
            Layer::Pak(..) => None,
        })
    }

    /// The chunk `id`, as [`Mounted::chunk`] finds it, as ranges `reader` reads: a package's header without its objects.
    pub fn chunk_member<'a>(&'a self, id: &ChunkId, reader: &'a mut Reader) -> Option<Member<'a, S>> {
        let shelf = self.holding(id)?;
        Some(Member(Ranged::Container(urtext_iostore::Member::new(&mut reader.containers, &shelf.parts, shelf.container.find(id)?))))
    }

    /// The file at `path` as ranges `reader` reads, a block at a time; none where none is held there.
    pub fn member<'a>(&'a self, path: &str, reader: &'a mut Reader) -> Result<Option<Member<'a, S>>, Refused> {
        let Some(held) = self.held(path) else { return Ok(None) };
        Ok(Some(Member(match &self.layers[held.layer as usize] {
            Layer::Pak(source, pak) => Ranged::Pak(urtext_pak::Member::new(&mut reader.paks, pak, source, pak.entry(held.file as usize)?)),
            Layer::Container(shelf) => Ranged::Container(urtext_iostore::Member::new(&mut reader.containers, &shelf.parts, shelf.container.file(held.file as usize).ok_or(UNLISTED)?)),
        })))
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
