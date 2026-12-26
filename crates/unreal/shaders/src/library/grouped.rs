// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::arrays::{array, Arrays};
use super::unpacked::Unpacked;
use super::{held, Listed, ShaderCode};
use urtext_cursor::{Cursor, Ranges, Refused};
use urtext_ids::{ChunkId, ChunkKind};

/// The version a library of a container states.
pub(super) const VERSION: u32 = 1;
// Its groups' chunks, its maps, its shaders' places, its groups, and the shaders of the maps and of the groups.
const SIZES: [usize; 5] = [12, 8, 8, 16, 4];
// A shader's place: its stage, then its group, then where in that it begins.
const STAGE: u32 = 4;
const PART: u32 = 30;

/// Shaders that lie in groups, each group a chunk of the container, packed as one.
pub(super) struct Grouped {
    codes: Vec<Code>,
    groups: Vec<Group>,
}

struct Code {
    group: u32,
    offset: u32,
    len: u32,
    stage: u8,
}

struct Group {
    id: ChunkId,
    packed: u32,
    size: u32,
}

const MISPLACED: Refused = Refused::Layout("a group's shaders");

pub(super) fn read(file: &mut dyn Ranges) -> Result<(Listed, Grouped), Refused> {
    let size = file.len();
    let arrays = Arrays::read(file, SIZES, |arrays| {
        let [chunks, maps, shaders, groups, _] = arrays.counts;
        [arrays.maps, arrays.shaders, chunks, arrays.end as usize] == [maps, shaders, groups, size as usize]
    })?;
    let [chunks, maps, shaders, groups, listed] = arrays.counts;
    let mut head = Vec::new();
    let (mut c, hashes) = arrays.bytes(file, &mut head)?;
    let ids = array(&mut c, chunks, |c| match c.take(12)?.split_first_chunk() {
        Some((name, &[kind])) if ChunkKind::told(kind, true) == ChunkKind::Shaders => Ok(ChunkId { name: *name, kind: ChunkKind::Shaders }),
        _ => Err(Refused::Layout("the chunk of a group of shaders")),
    })?;
    let spans = array(&mut c, maps, |c| Ok((c.u32()?, c.u32()?)))?;
    let places = array(&mut c, shaders, Cursor::u64)?;
    let groups = array(&mut c, groups, |c| Ok([c.u32()?, c.u32()?, c.u32()?, c.u32()?]))?;
    let indices = array(&mut c, listed, Cursor::u32)?;
    let mut codes: Vec<Code> = places
        .into_iter()
        .map(|place| {
            let part = |from: u32| (place >> from) as u32 & ((1 << PART) - 1);
            Code { group: part(STAGE), offset: part(STAGE + PART), len: u32::MAX, stage: place as u8 & ((1 << STAGE) - 1) }
        })
        .collect();
    let mut order = Vec::new();
    for (group, &[first, count, size, _]) in groups.iter().enumerate() {
        order.clear();
        for &shader in held(&indices, first, count).ok_or(MISPLACED)? {
            let code = codes.get(shader as usize).filter(|code| code.group as usize == group).ok_or(MISPLACED)?;
            order.push((code.offset, shader));
        }
        // Nothing says how long a shader is: the first begins its group, and each ends where the next begins.
        order.sort_unstable();
        let mut end = size;
        for &(offset, shader) in order.iter().rev() {
            codes[shader as usize].len = end.checked_sub(offset).filter(|&len| len != 0).ok_or(MISPLACED)?;
            end = offset;
        }
        if !order.is_empty() && end != 0 {
            return Err(MISPLACED);
        }
    }
    if codes.iter().any(|code| code.len == u32::MAX) {
        return Err(MISPLACED);
    }
    let groups = ids.into_iter().zip(groups).map(|(id, [_, _, size, packed])| Group { id, packed, size }).collect();
    Ok((Listed { hashes, spans, indices }, Grouped { codes, groups }))
}

impl Grouped {
    pub(super) fn len(&self) -> usize {
        self.codes.len()
    }

    pub(super) fn stage(&self, shader: u32) -> u8 {
        self.codes[shader as usize].stage
    }

    pub(super) fn place(&self, shader: u32) -> u64 {
        let code = &self.codes[shader as usize];
        u64::from(code.group) << 32 | u64::from(code.offset)
    }

    /// Each of `order`, in the order of their places, each group read and decoded once.
    pub(super) fn fetch(&self, code: &mut dyn ShaderCode, order: &[u32], each: &mut dyn FnMut(u32, &[u8])) -> Result<(), Refused> {
        let (mut stored, mut unpacked) = (Vec::new(), Unpacked::default());
        let group = |shader: u32| self.codes[shader as usize].group as usize;
        for shaders in order.chunk_by(|&a, &b| group(a) == group(b)) {
            let group = &self.groups[group(shaders[0])];
            code.group(&group.id, &mut stored)?;
            let whole = unpacked.of(stored.get(..group.packed as usize).ok_or(Refused::Short)?, group.size)?;
            for &shader in shaders {
                let code = &self.codes[shader as usize];
                each(shader, &whole[code.offset as usize..][..code.len as usize]);
            }
        }
        Ok(())
    }
}
