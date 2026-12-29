// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use urtext_cursor::{Cursor, Refused};

pub(crate) const REFUSED: Refused = Refused::Malformed("a morph target's packed movement");
// The thread group size of the engine's shader. Vertices of no bits take no room, so without this bound a few bytes
// could ask for gigabytes.
const MOST: usize = 64;
// The fewest bits that one `load` returns, whichever bit it starts at.
const LOADED: u32 = 57;

/// How far a morph target moves one vertex.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct Moved {
    /// The vertex, by its number in the level's buffers.
    pub vertex: u32,
    /// The offset added to its position.
    pub position: [f32; 3],
    /// The offset added to its normal.
    pub normal: [f32; 3],
}

// The offset of the position, that of the normal, then the vertex.
type Delta = [[u8; 4]; 7];
// A batch as the GPU reads it, and as a morph target stores it itself.
pub(crate) type Carded = [u8; 4 * 10];
type Own = [u8; 4 * 3 + 7 + 4 * 7];

/// How far a morph target moves the vertices of one level. It is decoded from the file's bytes as it is iterated.
///
/// Two are equal if they move the same vertices by the same offsets in the same order, however each is stored.
#[derive(Clone, Copy, Debug)]
pub struct Movement<'a> {
    written: Written<'a>,
    count: usize,
    // How many vertices the level has, not how many are moved.
    vertices: u32,
    words: &'a [u8],
    // The size of one step of a position offset and of a normal offset.
    steps: [f32; 2],
}

// One level's movement as the morph target itself packs it, not checked yet.
#[derive(Clone, Copy)]
pub(crate) struct Packing<'a> {
    batches: &'a [Own],
    words: &'a [u8],
    steps: [f32; 2],
}

// The number in `Own` is the unit, in bits, that its batches state their offsets in.
#[derive(Clone, Copy, Debug)]
enum Written<'a> {
    Whole(&'a [Delta]),
    Carded(&'a [Carded]),
    Own(&'a [Own], usize),
}

// Moved vertices, each of the same number of bits. One holds how far its index is past `first` plus its place in the
// batch, then each number as steps above the batch's least. `by` and `normal` are widths and leasts.
struct Batch {
    from: usize,
    count: u32,
    first: u32,
    index: u32,
    by: [(u32, i32); 3],
    normal: [(u32, i32); 3],
}

impl Batch {
    fn carded(held: &Carded) -> Batch {
        let word = |at: usize| u32::from_le_bytes(held.as_chunks().0[at]);
        let (widths, normals) = (word(1), word(6));
        let of = |held: u32, at: usize| held >> at & 0x1f;
        let turned = widths >> 20 & 1;
        Batch { from: (word(0) as usize).saturating_mul(8), count: widths >> 21, first: word(2), index: of(widths, 0), by: [0, 1, 2].map(|k| (of(widths, 5 + 5 * k), word(3 + k) as i32)), normal: [0, 1, 2].map(|k| (of(normals, 5 * k) * turned, word(7 + k) as i32 * turned as i32)) }
    }

    fn own(held: &Own, unit: usize) -> Batch {
        let word = |at: usize| u32::from_le_bytes([held[at], held[at + 1], held[at + 2], held[at + 3]]);
        let turned = word(8);
        Batch { from: (word(0) as usize).saturating_mul(unit), count: word(4), first: word(19), index: held[12].into(), by: [0, 1, 2].map(|k| (held[13 + k].into(), word(23 + 4 * k) as i32)), normal: [0, 1, 2].map(|k| (u32::from(held[16 + k]) * turned, word(35 + 4 * k) as i32 * turned as i32)) }
    }

    fn widths(&self) -> [u32; 2] {
        [self.index + self.by.iter().map(|held| held.0).sum::<u32>(), self.normal.iter().map(|held| held.0).sum()]
    }

    fn bits(&self) -> usize {
        self.count as usize * self.widths().iter().sum::<u32>() as usize
    }

    // Whether an engine could have written it. `mask` overflows for a width that this refuses.
    fn sound(&self) -> bool {
        self.count as usize <= MOST && [self.index].into_iter().chain(self.by.iter().chain(&self.normal).map(|held| held.0)).all(|width| width < u32::BITS)
    }

    fn fits(&self, words: &[u8], vertices: u32) -> bool {
        let held = self.sound() && self.from.checked_add(self.bits()).is_some_and(|end| end <= words.len() * 8);
        let most = u64::from(self.first) + u64::from(self.count) + u64::from(mask(self.index));
        held && (most <= u64::from(vertices) || {
            let each = self.widths().iter().sum::<u32>() as usize;
            (0..self.count).all(|n| u64::from(self.first) + u64::from(n) + (load(words, self.from + n as usize * each) & u64::from(mask(self.index))) < u64::from(vertices))
        })
    }

    fn read(&self, words: &[u8], steps: [f32; 2], to: &mut [Moved; MOST]) -> usize {
        let [near, far] = self.widths();
        let place = |held: [(u32, i32); 3], mut past: u32| held.map(|(width, least)| {
            let at = past;
            past += width;
            (at, mask(width), least)
        });
        let (index, by, normal) = (mask(self.index), place(self.by, self.index), place(self.normal, 0));
        let to = to.iter_mut().zip(self.first..).take(self.count as usize).zip((self.from..).step_by(((near + far) as usize).max(1)));
        if near <= LOADED && far <= LOADED {
            for ((moved, vertex), at) in to {
                let (held, turned) = (load(words, at), load(words, at + near as usize));
                let of = |held: u64, (past, mask, least): (u32, u32, i32), step: f32| least.wrapping_add(((held >> (past & 63)) as u32 & mask) as i32) as f32 * step;
                *moved = Moved { vertex: vertex + (held as u32 & index), position: by.map(|field| of(held, field, steps[0])), normal: normal.map(|field| of(turned, field, steps[1])) };
            }
        } else {
            for ((moved, vertex), at) in to {
                let of = |at: usize, (past, mask, least): (u32, u32, i32), step: f32| least.wrapping_add((load(words, at + past as usize) as u32 & mask) as i32) as f32 * step;
                *moved = Moved { vertex: vertex + (load(words, at) as u32 & index), position: by.map(|field| of(at, field, steps[0])), normal: normal.map(|field| of(at + near as usize, field, steps[1])) };
            }
        }
        self.count as usize
    }
}

fn mask(width: u32) -> u32 {
    (1 << width) - 1
}

// Returns the bits of `words` from bit `at` on, with zeros past the end.
#[inline]
fn load(words: &[u8], at: usize) -> u64 {
    let from = at / 8;
    let whole = match words.get(from..from + 8) {
        Some(held) => held.first_chunk().copied().unwrap_or_default(),
        None => std::array::from_fn(|k| words.get(from + k).copied().unwrap_or(0)),
    };
    u64::from_le_bytes(whole) >> (at % 8)
}

impl<'a> Packing<'a> {
    pub(crate) fn read(c: &mut Cursor<'a>) -> Result<Packing<'a>, Refused> {
        Ok(Packing { batches: c.elements(size_of::<Own>())?.1.as_chunks().0, words: c.elements(4)?.1, steps: [c.f32()?, c.f32()?] })
    }

    // Returns `None` if the batches' offsets match no known way of placing them.
    pub(crate) fn movement(self, vertices: u32) -> Result<Option<Movement<'a>>, Refused> {
        if !self.batches.iter().all(|batch| matches!(batch[8..12], [0 | 1, 0, 0, 0]) && Batch::own(batch, 1).sound()) {
            return Err(REFUSED);
        }
        // Each batch starts on a new 32-bit word, as in the GPU's form, its offset in bytes or in words. Or it follows
        // the one before at once, its offset in bits.
        let unit = [(32, 8), (32, 32), (1, 1)].into_iter().find(|&(from, unit)| {
            let mut end = 0usize;
            self.batches.iter().map(|batch| Batch::own(batch, unit)).all(|batch| {
                let at = end.next_multiple_of(from);
                end = at + batch.bits();
                batch.from == at
            })
        });
        unit.map(|(_, unit)| Movement::packed(Written::Own(self.batches, unit), self.words, self.steps, vertices)).transpose()
    }
}

impl<'a> Movement<'a> {
    pub(crate) const NONE: Movement<'static> = Movement { written: Written::Whole(&[]), count: 0, vertices: 0, words: &[], steps: [0.0; 2] };

    // Leaves out a vertex past the level's last, as an importer may write one.
    pub(crate) fn whole(c: &mut Cursor<'a>, count: usize, vertices: Option<u32>) -> Result<Option<Movement<'a>>, Refused> {
        let whole: &[Delta] = c.take(count.checked_mul(size_of::<Delta>()).ok_or(Refused::Short)?)?.as_chunks().0.as_chunks().0;
        let Some(vertices) = vertices else { return Ok(None) };
        let count = whole.iter().filter(|delta| u32::from_le_bytes(delta[6]) < vertices).count();
        Ok(Some(Movement { written: Written::Whole(whole), count, vertices, ..Movement::NONE }))
    }

    pub(crate) fn carded(batches: &'a [Carded], words: &'a [u8], steps: [f32; 2], vertices: u32) -> Result<Movement<'a>, Refused> {
        Movement::packed(Written::Carded(batches), words, steps, vertices)
    }

    fn packed(written: Written<'a>, words: &'a [u8], steps: [f32; 2], vertices: u32) -> Result<Movement<'a>, Refused> {
        let mut count = 0;
        let fits = (0..written.blocks()).all(|n| written.batch(n).is_none_or(|batch| {
            count += batch.count as usize;
            batch.fits(words, vertices)
        }));
        if fits { Ok(Movement { written, count, vertices, words, steps }) } else { Err(REFUSED) }
    }

    /// Returns the number of vertices it moves.
    pub fn len(&self) -> usize {
        self.count
    }

    /// Returns whether it moves no vertex.
    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    /// Returns each vertex it moves, and how far. Every vertex is one that the level has.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = Moved> + use<'a> {
        Moves { of: *self, block: 0, held: [Moved::default(); MOST], at: 0, end: 0, left: self.count }
    }
}

impl PartialEq for Movement<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.iter().eq(other.iter())
    }
}

impl Written<'_> {
    fn blocks(&self) -> usize {
        match self {
            Written::Whole(whole) => whole.len().div_ceil(MOST),
            Written::Carded(batches) => batches.len(),
            Written::Own(batches, _) => batches.len(),
        }
    }

    #[inline]
    fn batch(&self, n: usize) -> Option<Batch> {
        match self {
            Written::Whole(_) => None,
            Written::Carded(batches) => batches.get(n).map(Batch::carded),
            Written::Own(batches, unit) => batches.get(n).map(|batch| Batch::own(batch, *unit)),
        }
    }
}

// Decodes a batch at a time: one vertex at a time, the state kept between two costs more than the decoding.
struct Moves<'a> {
    of: Movement<'a>,
    block: usize,
    held: [Moved; MOST],
    at: usize,
    end: usize,
    left: usize,
}

impl Moves<'_> {
    #[inline(never)]
    fn fill(&mut self) {
        let Movement { written, words, steps, vertices, .. } = self.of;
        (self.at, self.end) = (0, match written {
            Written::Whole(whole) => {
                let whole = whole[self.block * MOST..].iter().take(MOST).filter(|delta| u32::from_le_bytes(delta[6]) < vertices);
                let mut count = 0;
                for (moved, &[x, y, z, i, j, k, vertex]) in self.held.iter_mut().zip(whole) {
                    *moved = Moved { vertex: u32::from_le_bytes(vertex), position: [x, y, z].map(f32::from_le_bytes), normal: [i, j, k].map(f32::from_le_bytes) };
                    count += 1;
                }
                count
            }
            _ => written.batch(self.block).map_or(0, |batch| batch.read(words, steps, &mut self.held)),
        });
        self.block += 1;
    }
}

impl Iterator for Moves<'_> {
    type Item = Moved;

    #[inline]
    fn next(&mut self) -> Option<Moved> {
        self.left = self.left.checked_sub(1)?;
        while self.at == self.end {
            self.fill();
        }
        self.at += 1;
        self.held.get(self.at - 1).copied()
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        (self.left, Some(self.left))
    }
}

impl ExactSizeIterator for Moves<'_> {}
