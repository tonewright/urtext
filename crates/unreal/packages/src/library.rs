// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::{HashMap, HashSet};
use std::hash::{BuildHasherDefault, Hasher};
use urtext_cursor::{Cursor, Ranges, Refused};

const VERSION: u32 = 2;
const SIZES: [u64; 6] = [20, 20, 16, 17, 16, 4];
const GAP: u64 = 64 * 1024;
const BATCH: u64 = 4 * 1024 * 1024;

/// A shader map's SHA-1, which a material keeps and a library lists.
pub type ShaderHash = [u8; 20];

#[derive(Default)]
struct Prefix(u64);

impl Hasher for Prefix {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        self.0 = bytes.iter().fold(self.0, |h, &b| h.rotate_left(8) ^ u64::from(b));
    }

    fn write_u64(&mut self, n: u64) {
        self.0 = n;
    }
}

#[derive(Clone, Copy)]
struct Code {
    offset: u64,
    size: u32,
    uncompressed: u32,
    stage: u8,
}

/// A shader library of Unreal's (`ShaderArchive-*.ushaderbytecode`): which shaders each shader map holds, and each
/// shader's compressed bytes by range, so one shader of gigabytes costs a few blocks.
pub struct ShaderLibrary {
    hashes: Vec<ShaderHash>,
    by_prefix: HashMap<u64, u32, BuildHasherDefault<Prefix>>,
    crowded: Vec<u32>,
    spans: Vec<(u32, u32)>,
    indices: Vec<u32>,
    codes: Vec<Code>,
    code: u64,
}

fn prefix(hash: &[u8]) -> u64 {
    u64::from_le_bytes(hash[..8].try_into().expect("a hash is 20 bytes"))
}

impl ShaderLibrary {
    /// The library `file` holds, its header read whole.
    pub fn read(file: &mut dyn Ranges) -> Result<ShaderLibrary, Refused> {
        let mut at = 4u64;
        let mut small = Vec::new();
        file.range(0, 4, &mut small)?;
        if Cursor::new(&small).u32()? != VERSION {
            return Err(Refused::Magic);
        }
        let mut counts = [0u64; 6];
        for (count, size) in counts.iter_mut().zip(SIZES) {
            file.range(at, 4, &mut small)?;
            *count = u64::from(Cursor::new(&small).u32()?);
            at = count.checked_mul(size).and_then(|n| at.checked_add(4 + n)).filter(|&end| end <= file.len()).ok_or(Refused::Layout("a library's arrays"))?;
        }
        if counts[0] != counts[2] {
            return Err(Refused::Layout("a library's arrays"));
        }
        let mut head = Vec::new();
        file.range(0, at as usize, &mut head)?;
        let mut c = Cursor::new(&head);
        c.skip(8)?;
        let n = |k: usize| counts[k] as usize;
        let hashes: Vec<ShaderHash> = (0..n(0)).map(|_| c.take(20).map(|h| h.try_into().expect("20 bytes"))).collect::<Result<_, _>>()?;
        c.skip(4 + 20 * n(1) + 4)?;
        let mut spans = Vec::with_capacity(n(2));
        for _ in 0..n(2) {
            spans.push((c.u32()?, c.u32()?));
            c.skip(8)?;
        }
        c.skip(4)?;
        let mut codes = Vec::with_capacity(n(3));
        for _ in 0..n(3) {
            codes.push(Code { offset: c.u64()?, size: c.u32()?, uncompressed: c.u32()?, stage: c.u8()? });
        }
        c.skip(4 + 16 * n(4) + 4)?;
        let indices: Vec<u32> = (0..n(5)).map(|_| c.u32()).collect::<Result<_, _>>()?;
        if indices.iter().any(|&shader| shader as usize >= codes.len()) || spans.iter().any(|&(first, count)| (first as usize).checked_add(count as usize).is_none_or(|end| end > indices.len())) {
            return Err(Refused::Layout("a shader map's shaders"));
        }
        let held = file.len() - at;
        if codes.iter().any(|code| code.offset.checked_add(u64::from(code.size)).is_none_or(|end| end > held)) {
            return Err(Refused::Layout("a shader's place"));
        }
        let mut by_prefix = HashMap::default();
        let mut crowded = Vec::new();
        for (map, hash) in hashes.iter().enumerate() {
            if let Some(first) = by_prefix.insert(prefix(hash), map as u32) {
                crowded.extend([first, map as u32]);
            }
        }
        crowded.sort_unstable_by_key(|&map| (hashes[map as usize], map));
        crowded.dedup();
        Ok(ShaderLibrary { hashes, by_prefix, crowded, spans, indices, codes, code: at })
    }

    /// How many shader maps it lists.
    pub fn maps(&self) -> usize {
        self.hashes.len()
    }

    /// The map `hash` names.
    pub fn map(&self, hash: &ShaderHash) -> Option<usize> {
        let found = self.by_prefix.get(&prefix(hash)).map(|&map| map as usize).filter(|&map| self.hashes[map] == *hash);
        found.or_else(|| {
            let from = self.crowded.partition_point(|&map| self.hashes[map as usize] < *hash);
            self.crowded.get(from).map(|&map| map as usize).filter(|&map| self.hashes[map] == *hash)
        })
    }

    /// Each map whose hash lies in `bytes`, once and in order of first sight: the maps a material's cooked bytes keep.
    pub fn maps_in(&self, bytes: &[u8]) -> Vec<usize> {
        self.maps_at(bytes).into_iter().map(|(map, _)| map).collect()
    }

    /// [`ShaderLibrary::maps_in`], each map with where its hash first lies in `bytes`.
    pub fn maps_at(&self, bytes: &[u8]) -> Vec<(usize, usize)> {
        let (mut found, mut met) = (Vec::new(), HashSet::new());
        for (at, window) in bytes.windows(20).enumerate() {
            if !self.by_prefix.contains_key(&prefix(window)) {
                continue;
            }
            if let Some(map) = self.map(window.try_into().expect("a window of 20")) {
                if met.insert(map) {
                    found.push((map, at));
                }
            }
        }
        found
    }

    /// The shaders map `map` holds, by their number in the library. Panics past [`ShaderLibrary::maps`].
    pub fn shaders(&self, map: usize) -> &[u32] {
        let (first, count) = self.spans[map];
        &self.indices[first as usize..(first + count) as usize]
    }

    /// The stage byte the library gives `shader`, one of a map's, as the engine numbers its stages.
    pub fn stage(&self, shader: u32) -> u8 {
        self.codes[shader as usize].stage
    }

    /// `shaders` in the order of their place in the file, a shader of the same place by its number.
    pub fn order(&self, shaders: &mut [u32]) {
        shaders.sort_unstable_by_key(|&shader| (self.codes[shader as usize].offset, shader));
    }

    /// Each of `shaders` once, decoded, in the order of their place in the file: nearby shaders are read together, so a
    /// block is decoded once for all that lie in it.
    pub fn fetch(&self, file: &mut dyn Ranges, shaders: &[u32], each: &mut dyn FnMut(u32, &[u8])) -> Result<(), Refused> {
        if shaders.iter().any(|&shader| shader as usize >= self.codes.len()) {
            return Err(Refused::Layout("a shader's number"));
        }
        let mut order: Vec<u32> = shaders.to_vec();
        self.order(&mut order);
        order.dedup();
        let (mut stored, mut made) = (Vec::new(), Vec::new());
        let mut at = 0;
        while at < order.len() {
            let first = self.codes[order[at] as usize];
            let mut end = first.offset + u64::from(first.size);
            let mut stop = at + 1;
            while let Some(&next) = order.get(stop) {
                let next = self.codes[next as usize];
                if next.offset > end + GAP || next.offset + u64::from(next.size) - first.offset > BATCH {
                    break;
                }
                end = end.max(next.offset + u64::from(next.size));
                stop += 1;
            }
            let from = self.code.checked_add(first.offset).ok_or(Refused::Short)?;
            file.range(from, (end - first.offset) as usize, &mut stored)?;
            for &shader in &order[at..stop] {
                let code = self.codes[shader as usize];
                let place = (code.offset - first.offset) as usize;
                if u64::from(code.uncompressed) > lz4_block::most(u64::from(code.size)) {
                    return Err(Refused::Corrupt);
                }
                made.resize(code.uncompressed as usize, 0);
                lz4_block::decode(&stored[place..place + code.size as usize], &mut made).map_err(|_| Refused::Corrupt)?;
                each(shader, &made);
            }
            at = stop;
        }
        Ok(())
    }
}
