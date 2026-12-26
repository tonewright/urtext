// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use urtext_cursor::{Cursor, Refused};

const REFUSED: Refused = Refused::Layout("a morph target's packed movement");
// What a thread group of the engine's shader takes. One of no bits is as long, so more would let a few bytes ask for gigabytes.
const MOST: usize = 64;
// What one `load` holds at the least, from any bit.
const LOADED: u32 = 57;

/// How far a morph target moves a vertex.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct Moved {
    /// The vertex, by its place in its level's buffers.
    pub vertex: u32,
    /// How far.
    pub by: [f32; 3],
    /// What is added to its normal.
    pub normal: [f32; 3],
}

// What it moves a vertex by, what it adds to its normal, and the vertex.
type Delta = [[u8; 4]; 7];
// A batch as the graphics card reads one, and as a target keeps one itself.
pub(crate) type Carded = [u8; 4 * 10];
type Own = [u8; 4 * 3 + 7 + 4 * 7];

/// How far a morph target moves each vertex of a level that it moves, read out of its file as it is asked for.
///
/// Two are equal where they move the same vertices as far, however each is written.
#[derive(Clone, Copy, Debug)]
pub struct Movement<'a> {
    written: Written<'a>,
    count: usize,
    // How many its level has.
    vertices: u32,
    words: &'a [u8],
    // The sizes of a movement's and a normal's.
    steps: [f32; 2],
}

/// What a target keeps packed of a level itself, not yet looked into.
#[derive(Clone, Copy)]
pub(crate) struct Packing<'a> {
    batches: &'a [Own],
    words: &'a [u8],
    steps: [f32; 2],
}

// How it is written; of a target's own batches, how many bits each counts its place in.
#[derive(Clone, Copy, Debug)]
enum Written<'a> {
    Whole(&'a [Delta]),
    Carded(&'a [Carded]),
    Own(&'a [Own], usize),
}

// Vertices a target moves, each as many bits as the next: how far past the one before its index is, then how far each number
// is past the least of them, in steps of one size.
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

    // Whether it is one an engine makes, whose bits can be counted.
    fn sound(&self) -> bool {
        self.count as usize <= MOST && [self.index].into_iter().chain(self.by.iter().chain(&self.normal).map(|held| held.0)).all(|width| width < u32::BITS)
    }

    // Whether `words` hold it, and it moves none but so many `vertices`.
    fn fits(&self, words: &[u8], vertices: u32) -> bool {
        let held = self.sound() && self.from.checked_add(self.bits()).is_some_and(|end| end <= words.len() * 8);
        let most = u64::from(self.first) + u64::from(self.count) + u64::from(mask(self.index));
        held && (most <= u64::from(vertices) || {
            let each = self.widths().iter().sum::<u32>() as usize;
            (0..self.count).all(|n| u64::from(self.first) + u64::from(n) + (load(words, self.from + n as usize * each) & u64::from(mask(self.index))) < u64::from(vertices))
        })
    }

    // Those it moves, laid in `to`, and how many.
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
                *moved = Moved { vertex: vertex + (held as u32 & index), by: by.map(|field| of(held, field, steps[0])), normal: normal.map(|field| of(turned, field, steps[1])) };
            }
        } else {
            for ((moved, vertex), at) in to {
                let of = |at: usize, (past, mask, least): (u32, u32, i32), step: f32| least.wrapping_add((load(words, at + past as usize) as u32 & mask) as i32) as f32 * step;
                *moved = Moved { vertex: vertex + (load(words, at) as u32 & index), by: by.map(|field| of(at, field, steps[0])), normal: normal.map(|field| of(at + near as usize, field, steps[1])) };
            }
        }
        self.count as usize
    }
}

fn mask(width: u32) -> u32 {
    (1 << width) - 1
}

// What `words` hold from bit `at`, and zeros past their end.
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
        let batches = c.count()?;
        let batches = c.take(batches.checked_mul(size_of::<Own>()).ok_or(Refused::Short)?)?.as_chunks().0;
        let words = c.count()?;
        Ok(Packing { batches, words: c.take(words.checked_mul(4).ok_or(Refused::Short)?)?, steps: [c.f32()?, c.f32()?] })
    }

    /// How far it moves each vertex of a level of so many; none where its batches say they begin where no way known of placing
    /// them puts them.
    pub(crate) fn movement(self, vertices: u32) -> Result<Option<Movement<'a>>, Refused> {
        if !self.batches.iter().all(|batch| matches!(batch[8..12], [0 | 1, 0, 0, 0]) && Batch::own(batch, 1).sound()) {
            return Err(REFUSED);
        }
        // From a word of its own, as the graphics card's are, said in bytes or in words; or right after the one before, in bits.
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
    /// Of no vertex.
    pub(crate) const NONE: Movement<'static> = Movement { written: Written::Whole(&[]), count: 0, vertices: 0, words: &[], steps: [0.0; 2] };

    /// The next `count` movements, each written whole, where `vertices` says how many their level has. One of a vertex past them
    /// is left out: an importer may leave one.
    pub(crate) fn whole(c: &mut Cursor<'a>, count: usize, vertices: Option<u32>) -> Result<Option<Movement<'a>>, Refused> {
        let whole: &[Delta] = c.take(count.checked_mul(size_of::<Delta>()).ok_or(Refused::Short)?)?.as_chunks().0.as_chunks().0;
        let Some(vertices) = vertices else { return Ok(None) };
        let count = whole.iter().filter(|delta| u32::from_le_bytes(delta[6]) < vertices).count();
        Ok(Some(Movement { written: Written::Whole(whole), count, vertices, ..Movement::NONE }))
    }

    /// Those of `batches` as the graphics card reads them, whose bits `words` hold.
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

    /// How many vertices it moves.
    pub fn len(&self) -> usize {
        self.count
    }

    /// Whether it moves none.
    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    /// Each vertex it moves and how far, one its level holds.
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

// Reads as many as a batch holds at a time: one by one, what is kept between two costs more than reading does.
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
                    *moved = Moved { vertex: u32::from_le_bytes(vertex), by: [x, y, z].map(f32::from_le_bytes), normal: [i, j, k].map(f32::from_le_bytes) };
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
