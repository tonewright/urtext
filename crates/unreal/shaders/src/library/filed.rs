// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::arrays::{array, Arrays};
use super::unpacked::Unpacked;
use super::{Listed, ShaderCode};
use urtext_cursor::{Cursor, Ranges, Refused};

// The version stated by a library that is a file of its own.
pub(super) const VERSION: u32 = 2;
// The size of an element of each array: maps, places of shaders, ranges to preload, and the shaders of the maps.
const SIZES: [usize; 4] = [16, 17, 16, 4];
// The most bytes read and dropped between two shaders to read both in one call, and the most read in one call. They
// save calls and keep the buffer small. Other sizes were not measured.
const GAP: u64 = 64 * 1024;
const BATCH: u64 = 4 * 1024 * 1024;

// The code of each shader lies in the library's own file, after its arrays.
pub(super) struct Filed {
    codes: Vec<Code>,
    from: u64,
}

#[derive(Clone, Copy)]
struct Code {
    offset: u64,
    packed: u32,
    size: u32,
    stage: u8,
}

impl Code {
    fn end(&self) -> u64 {
        self.offset + u64::from(self.packed)
    }
}

pub(super) fn read(file: &mut dyn Ranges) -> Result<(Listed, Filed), Refused> {
    let arrays = Arrays::read(file, SIZES, |arrays| [arrays.maps, arrays.shaders] == [arrays.counts[0], arrays.counts[1]])?;
    let [maps, shaders, ahead, listed] = arrays.counts;
    let mut head = Vec::new();
    let (mut c, hashes) = arrays.bytes(file, &mut head)?;
    let spans = array(&mut c, maps, |c| Ok(((c.u32()?, c.u32()?), c.skip(8)?).0))?;
    let codes = array(&mut c, shaders, |c| Ok(Code { offset: c.u64()?, packed: c.u32()?, size: c.u32()?, stage: c.u8()? }))?;
    c.skip(4 + 16 * ahead)?;
    let indices = array(&mut c, listed, Cursor::u32)?;
    let held = file.len() - arrays.end;
    if codes.iter().any(|code| code.offset.checked_add(u64::from(code.packed)).is_none_or(|end| end > held)) {
        return Err(Refused::Malformed("a shader's place"));
    }
    Ok((Listed { hashes, spans, indices }, Filed { codes, from: arrays.end }))
}

impl Filed {
    pub(super) fn len(&self) -> usize {
        self.codes.len()
    }

    pub(super) fn stage(&self, shader: u32) -> u8 {
        self.codes[shader as usize].stage
    }

    pub(super) fn place(&self, shader: u32) -> u64 {
        self.codes[shader as usize].offset
    }

    // Shaders that lie near each other are read together, so that a compressed block of the file is decoded once for
    // all of them.
    pub(super) fn fetch(&self, code: &mut dyn ShaderCode, order: &[u32], each: &mut dyn FnMut(u32, &[u8])) -> Result<(), Refused> {
        let (mut stored, mut unpacked) = (Vec::new(), Unpacked::default());
        let mut at = 0;
        while at < order.len() {
            let first = self.codes[order[at] as usize];
            let mut end = first.end();
            let mut stop = at + 1;
            while let Some(&next) = order.get(stop) {
                let next = self.codes[next as usize];
                if next.offset > end + GAP || next.end() - first.offset > BATCH {
                    break;
                }
                end = end.max(next.end());
                stop += 1;
            }
            let from = self.from.checked_add(first.offset).ok_or(Refused::Short)?;
            code.range(from, (end - first.offset) as usize, &mut stored)?;
            for &shader in &order[at..stop] {
                let code = self.codes[shader as usize];
                let place = (code.offset - first.offset) as usize;
                each(shader, unpacked.of(&stored[place..][..code.packed as usize], code.size)?);
            }
            at = stop;
        }
        Ok(())
    }
}
