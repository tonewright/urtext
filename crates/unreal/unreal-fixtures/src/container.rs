// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;

use crate::pak::sealed;
use crate::{codec_name, Packing, W};

const NONE: u32 = u32::MAX;
const HEADER: u32 = 144;

/// A chunk of an IoStore container.
pub struct Cooked {
    /// The chunk's id. The last of its 12 bytes is the chunk type.
    pub id: [u8; 12],
    /// The path it was cooked to, from the root, if it has one.
    pub path: Option<&'static str>,
    /// The chunk's bytes.
    pub data: Vec<u8>,
    /// Whether it is stored in compressed blocks.
    pub compressed: bool,
}

impl Cooked {
    /// Returns a compressed chunk whose id is made of `id` and the chunk type `kind`.
    pub fn of(id: u64, kind: u8, path: Option<&'static str>, data: Vec<u8>) -> Cooked {
        let mut name = [0; 12];
        name[..8].copy_from_slice(&id.to_le_bytes());
        name[11] = kind;
        Cooked { id: name, path, data, compressed: true }
    }
}

/// How to write a container. The default is version 5 with Oodle blocks, one `.ucas` file and no encryption.
pub struct Shelving<'k> {
    /// The table's version. Paths exist from version 2 on, several `.ucas` files from 3, and the hash that finds a
    /// chunk from 4.
    pub version: u8,
    /// The codec of the compressed chunks.
    pub packing: Packing,
    /// The size of a block in bytes, before compression.
    pub block: usize,
    /// The most bytes a `.ucas` file holds, a multiple of 16. A chunk is never split, so none may be larger.
    pub part: u64,
    /// The key that encrypts the paths and the blocks, if any.
    pub key: Option<&'k [u8; 32]>,
    /// Whether the table is signed. The signatures are zeros.
    pub signed: bool,
    /// How many of the last chunks the table lists apart instead of in its hash, from version 5 on. Chunks that share a
    /// seed with them are listed apart too.
    pub apart: usize,
}

impl Default for Shelving<'_> {
    fn default() -> Self {
        Shelving { version: 5, packing: Packing::Oodle, block: 0x1000, part: 1 << 30, key: None, signed: false, apart: 0 }
    }
}

/// Returns a container's header chunk (`FIoContainerHeader`) as Unreal 5 writes it at `version`. Each of `packages` is
/// a package's id and the ids it imports from.
pub fn listing(version: u32, packages: &[(u64, &[u64])]) -> Vec<u8> {
    let (mut entries, mut lists, head) = (W::default(), W::default(), if version < 3 { 24 } else { 16 });
    for (n, (_, imported)) in packages.iter().enumerate() {
        entries.zeros(head - 16).u32(imported.len() as u32).u32(((packages.len() - n) * head - head + 16) as u32 + lists.at() as u32).zeros(8);
        imported.iter().for_each(|&id| _ = lists.u64(id));
    }
    let mut w = W::default();
    w.u32(0x496f_436e).u32(version).u64(77);
    if version < 2 {
        w.u32(packages.len() as u32);
    }
    w.i32(packages.len() as i32);
    packages.iter().for_each(|&(id, _)| _ = w.u64(id));
    w.i32((entries.at() + lists.at()) as i32).0.extend([entries.0, lists.0].concat());
    w.zeros(20);
    w.0
}

/// Returns a container's files: the table (`.utoc`), then each `.ucas`.
pub fn container(chunks: &[Cooked], shelving: &Shelving) -> (Vec<u8>, Vec<Vec<u8>>) {
    let mut parts = vec![W::default()];
    let hashed = if shelving.version >= 4 { hash(chunks, shelving) } else { Hashed { slots: (0..chunks.len()).collect(), seeds: Vec::new(), apart: Vec::new() } };
    let (mut ids, mut extents, mut blocks) = (vec![0; 12 * chunks.len()], vec![0; 10 * chunks.len()], W::default());
    let mut count = 0u64;
    for (chunk, slot) in chunks.iter().zip(&hashed.slots) {
        ids[slot * 12..][..12].copy_from_slice(&chunk.id);
        extents[slot * 10..][..5].copy_from_slice(&(count * shelving.block as u64).to_be_bytes()[3..]);
        extents[slot * 10 + 5..][..5].copy_from_slice(&(chunk.data.len() as u64).to_be_bytes()[3..]);
        let stored: Vec<(Vec<u8>, usize)> = chunk.data.chunks(shelving.block).map(|data| (if chunk.compressed { shelving.packing.pack(data) } else { data.to_vec() }, data.len())).collect();
        let whole: usize = stored.iter().map(|(bytes, _)| bytes.len().next_multiple_of(16)).sum();
        if parts[parts.len() - 1].at() + whole as u64 > shelving.part {
            parts.push(W::default());
        }
        let n = parts.len() - 1;
        for (bytes, size) in stored {
            let place = n as u64 * shelving.part + parts[n].at();
            blocks.0.extend(&place.to_le_bytes()[..5]);
            blocks.0.extend(&(bytes.len() as u32).to_le_bytes()[..3]);
            blocks.0.extend(&(size as u32).to_le_bytes()[..3]);
            blocks.u8(chunk.compressed as u8);
            let mut bytes = sealed(bytes, shelving.key);
            bytes.resize(bytes.len().next_multiple_of(16), 0);
            parts[n].0.extend(bytes);
            count += 1;
        }
    }
    let Hashed { slots, seeds, apart } = hashed;
    let listed = if shelving.version >= 2 { sealed(directory(chunks, &slots), shelving.key) } else { Vec::new() };

    let mut toc = W::default();
    toc.0.extend(b"-==--==--==--==-");
    toc.u8(shelving.version).zeros(3).u32(HEADER).u32(chunks.len() as u32).u32(count as u32).u32(12).u32(1).u32(32).u32(shelving.block as u32);
    toc.u32(listed.len() as u32).u32(parts.len() as u32).u64(77).zeros(16);
    toc.u8(u8::from(shelving.key.is_some()) << 1 | u8::from(shelving.signed) << 2 | u8::from(!listed.is_empty()) << 3).zeros(3);
    toc.u32(seeds.len() as u32).u64(shelving.part).u32(apart.len() as u32).zeros(44);
    toc.0.extend([ids, extents].concat());
    seeds.iter().chain(&apart).for_each(|&n| _ = toc.i32(n));
    toc.0.extend(blocks.0);
    let named = toc.at() as usize;
    toc.0.extend(codec_name(shelving.packing).as_bytes());
    toc.0.resize(named + 32, 0);
    if shelving.signed {
        toc.u32(8).zeros(16 + 20 * count as usize);
    }
    toc.0.extend(listed);
    toc.zeros(33 * chunks.len());
    (toc.0, parts.into_iter().map(|part| part.0).collect())
}

fn hashed(id: &[u8; 12], seed: u64) -> u64 {
    let from = if seed == 0 { 0xcbf2_9ce4_8422_2325 } else { seed };
    id.iter().fold(from, |hash, &byte| hash.wrapping_mul(0x0000_0100_0000_01b3) ^ u64::from(byte))
}

struct Hashed {
    slots: Vec<usize>,
    seeds: Vec<i32>,
    apart: Vec<i32>,
}

// A group's seed must send all its chunks to free slots, so the largest groups go first, while most slots are free. A
// chunk alone in its group takes any slot, which its seed names as a negative number.
fn hash(chunks: &[Cooked], shelving: &Shelving) -> Hashed {
    let count = chunks.len();
    let mut grouped = vec![Vec::new(); count.div_ceil(2)];
    let groups = grouped.len() as u64;
    chunks.iter().enumerate().for_each(|(n, chunk)| grouped[(hashed(&chunk.id, 0) % groups) as usize].push(n));
    let mut order: Vec<usize> = (0..grouped.len()).collect();
    order.sort_by_key(|&group| std::cmp::Reverse(grouped[group].len()));
    let (mut slots, mut taken) = (vec![0; count], vec![false; count]);
    let (mut seeds, mut apart) = (vec![0; grouped.len()], Vec::new());
    for group in order {
        let held = &grouped[group];
        let loose = shelving.version >= 5 && held.iter().any(|&n| n + shelving.apart >= count);
        if loose || held.len() == 1 {
            for &n in held {
                slots[n] = taken.iter().position(|taken| !taken).expect("a slot a chunk");
                taken[slots[n]] = true;
                seeds[group] = if loose { i32::MIN } else { -(slots[n] as i32) - 1 };
            }
            apart.extend(held.iter().filter(|_| loose).map(|&n| slots[n] as i32));
        } else if !held.is_empty() {
            let led = |seed: i32| -> Option<Vec<usize>> {
                let led: Vec<usize> = held.iter().map(|&n| (hashed(&chunks[n].id, seed as u64) % count as u64) as usize).collect();
                led.iter().enumerate().all(|(n, slot)| !taken[*slot] && !led[..n].contains(slot)).then_some(led)
            };
            let (seed, led) = (1..1 << 20).find_map(|seed| Some((seed, led(seed)?))).expect("a seed for the group, as five chunks have where four may not");
            seeds[group] = seed;
            held.iter().zip(led).for_each(|(&n, slot)| (slots[n], taken[slot]) = (slot, true));
        }
    }
    Hashed { slots, seeds, apart }
}

#[derive(Default)]
struct Folder {
    folders: BTreeMap<&'static str, Folder>,
    files: Vec<(&'static str, u32)>,
}

fn directory(chunks: &[Cooked], slots: &[usize]) -> Vec<u8> {
    let mut root = Folder::default();
    for (chunk, &slot) in chunks.iter().zip(slots) {
        let Some(path) = chunk.path else { continue };
        let (folders, name) = path.rsplit_once('/').unwrap_or(("", path));
        let folder = folders.split('/').filter(|name| !name.is_empty()).fold(&mut root, |folder, name| folder.folders.entry(name).or_default());
        folder.files.push((name, slot as u32));
    }
    let (mut folders, mut files, mut names) = (Vec::new(), Vec::new(), Vec::new());
    listed(&root, None, &mut folders, &mut files, &mut names);
    let mut directory = W::default();
    directory.fstring("../../../").i32(folders.len() as i32);
    folders.iter().flatten().for_each(|&word| _ = directory.u32(word));
    directory.i32(files.len() as i32);
    files.iter().flatten().for_each(|&word| _ = directory.u32(word));
    directory.i32(names.len() as i32);
    names.iter().for_each(|name| _ = directory.fstring(name));
    directory.0
}

fn listed(folder: &Folder, name: Option<&'static str>, folders: &mut Vec<[u32; 4]>, files: &mut Vec<[u32; 3]>, names: &mut Vec<&'static str>) -> u32 {
    let at = folders.len();
    let mut called = |name| {
        names.push(name);
        names.len() as u32 - 1
    };
    let own = name.map_or(NONE, &mut called);
    let mut first = NONE;
    for &(name, chunk) in folder.files.iter().rev() {
        files.push([called(name), first, chunk]);
        first = files.len() as u32 - 1;
    }
    folders.push([own, NONE, NONE, first]);
    let mut child = NONE;
    for (name, inner) in folder.folders.iter().rev() {
        let inner = listed(inner, Some(name), folders, files, names);
        folders[inner as usize][2] = child;
        child = inner;
    }
    folders[at][1] = child;
    at as u32
}
