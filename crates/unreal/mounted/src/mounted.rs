// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use hashbrown::{DefaultHashBuilder, HashTable};
use read_at::ReadAt;
use std::fmt;
use std::hash::{BuildHasher, Hasher};
use std::sync::OnceLock;
use urtext_cursor::Refused;
use urtext_iostore::{ChunkId, ChunkKind, PackageId};
use urtext_names::{game_parts, one_name};

use crate::archive::{Archive, Layer, Shelf};
use crate::reader::{Member, Ranged, Reader};

const PART: usize = 64;
const UNLISTED: Refused = Refused::Malformed("a file number");

/// Paks and IoStore containers mounted over each other, with the sources they are read from.
///
/// Paths are compared as the engine compares them, ignoring ASCII case. The last mounted archive that holds a path
/// wins. A pak may also delete a file that an archive below it holds.
pub struct Mounted<S> {
    layers: Vec<Layer<S>>,
    files: HashTable<Held>,
    hasher: DefaultHashBuilder,
    named: OnceLock<HashTable<Held>>,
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

    fn is<S>(&self, hash: u32, path: &str, layers: &[Layer<S>]) -> bool {
        self.hash == hash && self.path(layers).eq_ignore_ascii_case(path)
    }
}

impl<S> fmt::Debug for Mounted<S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Mounted").field("archives", &self.layers.len()).field("files", &self.files.len()).finish_non_exhaustive()
    }
}

impl<S> Default for Mounted<S> {
    fn default() -> Self {
        Mounted { layers: Vec::new(), files: HashTable::new(), hasher: DefaultHashBuilder::default(), named: OnceLock::new() }
    }
}

impl<S: ReadAt> Mounted<S> {
    /// Mounts `archive` over those already mounted. Does nothing if `archive` was not [opened](Archive::open).
    pub fn mount(&mut self, archive: Archive<S>) {
        let Some(layer) = archive.layer() else { return };
        self.named = OnceLock::new();
        if let Layer::Pak(_, pak) = &layer {
            for path in pak.deleted() {
                let hash = hash(&self.hasher, path);
                if let Ok(held) = self.files.find_entry(spread(hash), |held| held.is(hash, path, &self.layers)) {
                    held.remove();
                }
            }
        }
        self.over(layer);
    }

    fn over(&mut self, layer: Layer<S>) {
        let n = self.layers.len() as u32;
        self.layers.push(layer);
        let (layers, layer) = (&self.layers, &self.layers[n as usize]);
        let placed = |held: &Held| spread(held.hash);
        self.files.reserve(layer.len(), placed);
        for at in 0..layer.len() {
            let path = layer.path(at);
            let held = Held { hash: hash(&self.hasher, path), layer: n, file: at as u32 };
            match self.files.find_mut(placed(&held), |under| under.is(held.hash, path, layers)) {
                Some(under) => *under = held,
                None => _ = self.files.insert_unique(placed(&held), held, placed),
            }
        }
    }

    /// Returns the path of every file, in no particular order.
    pub fn paths(&self) -> impl Iterator<Item = &str> + '_ {
        self.files.iter().map(|held| held.path(&self.layers))
    }

    /// Whether there is a file at `path`.
    pub fn holds(&self, path: &str) -> bool {
        self.held(path).is_some()
    }

    /// Returns the path of every file, archive by archive, in the order in which their bytes lie on disk.
    pub fn in_disk_order(&self) -> Vec<&str> {
        let place = |held: &Held| (held.layer, self.layers[held.layer as usize].place(held.file as usize), held.file);
        let mut held: Vec<_> = self.files.iter().map(place).collect();
        held.sort_unstable();
        held.into_iter().map(|(layer, _, file)| self.layers[layer as usize].path(file as usize)).collect()
    }

    /// Returns the path of every package: a `.uasset` file, or a `.umap` for a level of the game. They are in the order
    /// in which their objects lie on disk, or near it if a patch holds a package's `.uexp` and not its header.
    pub fn packages(&self) -> Vec<&str> {
        let mut held: Vec<(u32, u32)> = self.files.iter().map(|held| (held.layer, held.file)).collect();
        // Sorted so that the paths are read in the order they lie in memory.
        held.sort_unstable();
        let mut packages: Vec<(Option<(u32, u64)>, &str)> = Vec::new();
        for (layer, file) in held {
            let held = &self.layers[layer as usize];
            let path = held.path(file as usize);
            if let Some(stem) = stem(path) {
                packages.push((self.objects(held, layer, file as usize, stem), path));
            }
        }
        packages.sort_unstable();
        packages.into_iter().map(|(_, path)| path).collect()
    }

    /// Returns the path of the package that the game calls `name` (`/Game/…/T_Hair_D`), or that holds the object of
    /// that path (`/Game/…/T_Hair_D.T_Hair_D`). Returns `None` if there is no such package.
    ///
    /// If the engine and the project both hold a package of that name, as two plugins may, this returns the project's.
    /// The first call after a mount goes through every path once.
    pub fn package_named(&self, name: &str) -> Option<&str> {
        let (root, rest) = name.strip_prefix('/')?.split_once('/')?;
        // A folder's name may contain a dot. In the last part of the path, a dot begins an object's name.
        let folder = rest.rfind('/').map_or(0, |at| at + 1);
        let asked = (root, rest[folder..].find('.').map_or(rest, |dot| &rest[..folder + dot]));
        let hash = hash_of(&self.hasher, &[asked.0, "/", asked.1]);
        let named = self.named.get_or_init(|| self.names());
        named.find(spread(hash), |held| held.hash == hash && named_in(held.path(&self.layers)).is_some_and(|named| same(named, asked))).map(|held| held.path(&self.layers))
    }

    fn names(&self) -> HashTable<Held> {
        let mut names: HashTable<Held> = HashTable::new();
        let engines = |path: &str| path.split('/').next().is_some_and(|first| one_name(first, "Engine"));
        for held in &self.files {
            let path = held.path(&self.layers);
            let Some(name) = named_in(path) else { continue };
            let hash = hash_of(&self.hasher, &[name.0, "/", name.1]);
            let held = Held { hash, layer: held.layer, file: held.file };
            let placed = |held: &Held| spread(held.hash);
            match names.find_mut(spread(hash), |under| under.hash == hash && named_in(under.path(&self.layers)).is_some_and(|named| same(named, name))) {
                Some(under) => {
                    let other = under.path(&self.layers);
                    // The engine's packages sort last. Between two others the path decides, not the table's order.
                    if (engines(path), path) < (engines(other), other) {
                        *under = held;
                    }
                }
                None => _ = names.insert_unique(spread(hash), held, placed),
            }
        }
        names
    }

    fn objects(&self, layer: &Layer<S>, number: u32, n: usize, stem: &str) -> Option<(u32, u64)> {
        let whole = |path: &str| path.strip_suffix(".uexp") == Some(stem);
        // An index lists a folder's files by name, so the two files of a package are usually next to each other.
        if let Some(beside) = [n + 1, n.wrapping_sub(1)].into_iter().find(|&beside| whole(layer.path(beside))) {
            return Some((number, layer.place(beside)?));
        }
        let place = |held: &Held| Some((held.layer, self.layers[held.layer as usize].place(held.file as usize)?));
        self.held(&format!("{stem}.uexp")).and_then(place).or_else(|| Some((number, layer.place(n)?)))
    }

    /// Returns the id of the chunk that holds the file at `path`, or `None` if a pak holds it or nothing does.
    pub fn chunk_of(&self, path: &str) -> Option<ChunkId> {
        let held = self.held(path)?;
        match &self.layers[held.layer as usize] {
            Layer::Pak(..) => None,
            Layer::Container(shelf) => shelf.container.file(held.file as usize).map(|chunk| chunk.id()),
        }
    }

    /// Reads the whole file at `path` into `out`, replacing its content. Returns `false` if there is no such file.
    /// `out` is left empty then, and if this fails.
    pub fn read(&self, path: &str, reader: &mut Reader, out: &mut Vec<u8>) -> Result<bool, Refused> {
        let read = match self.held(path) {
            Some(held) => self.fill(held, reader, out).map(|()| true),
            None => Ok(false),
        };
        // A successful read writes over what `out` held, as clearing it first would cost as much again.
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

    /// Reads the whole chunk `id` into `out`, from the last mounted container that holds it. Returns `false` if none
    /// does. `out` is left empty then, and if this fails. A chunk needs no path to be found so.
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

    /// Returns the packages that `package` imports from, as the last mounted container that holds it lists them. The
    /// imports of a package of Unreal 5.0 to 5.2 cannot be named without this list.
    ///
    /// Returns `None` if no container holds the package, or if its container does not list it, as in Unreal 4.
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

    /// Returns the chunk that [`Mounted::chunk`] finds, to be read by range, or `None` if no container holds it.
    pub fn chunk_member<'a>(&'a self, id: &ChunkId, reader: &'a mut Reader) -> Option<Member<'a, S>> {
        let shelf = self.holding(id)?;
        Some(Member(Ranged::Container(urtext_iostore::Member::new(&mut reader.containers, &shelf.parts, shelf.container.find(id)?))))
    }

    /// Returns the file at `path`, to be read by range, or `None` if there is no such file.
    pub fn member<'a>(&'a self, path: &str, reader: &'a mut Reader) -> Result<Option<Member<'a, S>>, Refused> {
        let Some(held) = self.held(path) else { return Ok(None) };
        Ok(Some(Member(match &self.layers[held.layer as usize] {
            Layer::Pak(source, pak) => Ranged::Pak(urtext_pak::Member::new(&mut reader.paks, pak, source, pak.entry(held.file as usize)?)),
            Layer::Container(shelf) => Ranged::Container(urtext_iostore::Member::new(&mut reader.containers, &shelf.parts, shelf.container.file(held.file as usize).ok_or(UNLISTED)?)),
        })))
    }

    fn held(&self, path: &str) -> Option<&Held> {
        let hash = hash(&self.hasher, path);
        self.files.find(spread(hash), |held| held.is(hash, path, &self.layers))
    }
}

fn hash(hasher: &DefaultHashBuilder, path: &str) -> u32 {
    hash_of(hasher, &[path])
}

fn hash_of(hasher: &DefaultHashBuilder, texts: &[&str]) -> u32 {
    let mut state = hasher.build_hasher();
    let mut folded = [0u8; PART];
    for part in texts.iter().flat_map(|text| text.as_bytes().chunks(PART)) {
        let folded = &mut folded[..part.len()];
        folded.copy_from_slice(part);
        folded.make_ascii_lowercase();
        state.write(folded);
    }
    state.finish() as u32
}

fn named_in(path: &str) -> Option<(&str, &str)> {
    game_parts(stem(path)?)
}

fn stem(path: &str) -> Option<&str> {
    path.strip_suffix(".uasset").or_else(|| path.strip_suffix(".umap"))
}

fn same(a: (&str, &str), b: (&str, &str)) -> bool {
    one_name(a.0, b.0) && one_name(a.1, b.1)
}

// `HashTable` uses both the lowest and the highest bits of a hash, so the 32 bits are spread over 64.
fn spread(hash: u32) -> u64 {
    u64::from(hash).wrapping_mul(0x9e37_79b9_7f4a_7c15)
}
