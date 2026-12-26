// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::hashes::Hashes;
use urtext_cursor::{Cursor, Ranges, Refused};

// The length of a hash, which nothing in the file states: 20 bytes for a SHA-1, or 8 from Unreal 5.8 on.
const HASHES: [usize; 2] = [20, 8];
const FROM: u64 = 4;

// After its version a library is a row of arrays, each preceded by its count: the hashes of its maps, the hashes of its
// shaders, then `N` arrays that differ between the two forms of library.
pub(super) struct Arrays<const N: usize> {
    width: usize,
    pub(super) maps: usize,
    pub(super) shaders: usize,
    pub(super) counts: [usize; N],
    pub(super) end: u64,
}

impl<const N: usize> Arrays<N> {
    // The length of a hash is the one by which the arrays add up to a library, which `fits` decides.
    pub(super) fn read(file: &mut dyn Ranges, sizes: [usize; N], fits: impl Fn(&Arrays<N>) -> bool) -> Result<Arrays<N>, Refused> {
        for width in HASHES {
            if let Some(arrays) = Arrays::with(file, width, sizes)?.filter(&fits) {
                return Ok(arrays);
            }
        }
        Err(Refused::Malformed("a library's arrays"))
    }

    fn with(file: &mut dyn Ranges, width: usize, sizes: [usize; N]) -> Result<Option<Arrays<N>>, Refused> {
        let (mut end, mut small) = (FROM, Vec::new());
        let mut next = |size: usize| -> Result<Option<usize>, Refused> {
            if end.checked_add(4).is_none_or(|from| from > file.len()) {
                return Ok(None);
            }
            file.range(end, 4, &mut small)?;
            let count = Cursor::new(&small).u32()?;
            let past = u64::from(count) * size as u64 + end + 4;
            Ok((past <= file.len()).then(|| {
                end = past;
                count as usize
            }))
        };
        let (Some(maps), Some(shaders)) = (next(width)?, next(width)?) else { return Ok(None) };
        let mut counts = [0; N];
        for (count, size) in counts.iter_mut().zip(sizes) {
            let Some(held) = next(size)? else { return Ok(None) };
            *count = held;
        }
        Ok(Some(Arrays { width, maps, shaders, counts, end }))
    }

    pub(super) fn bytes<'o>(&self, file: &mut dyn Ranges, out: &'o mut Vec<u8>) -> Result<(Cursor<'o>, Hashes), Refused> {
        file.range(0, usize::try_from(self.end).map_err(|_| Refused::Short)?, out)?;
        let mut c = Cursor::new(out);
        c.skip(FROM as usize + 4)?;
        let hashes = Hashes::new(c.take(self.maps * self.width)?.to_vec(), self.width);
        c.skip(4 + self.shaders * self.width)?;
        Ok((c, hashes))
    }
}

pub(super) fn array<'a, T>(c: &mut Cursor<'a>, count: usize, mut one: impl FnMut(&mut Cursor<'a>) -> Result<T, Refused>) -> Result<Vec<T>, Refused> {
    c.skip(4)?;
    let mut held = Vec::with_capacity(count);
    for _ in 0..count {
        held.push(one(c)?);
    }
    Ok(held)
}
