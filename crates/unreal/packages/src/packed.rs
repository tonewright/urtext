// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::movement::Movement;
use urtext_cursor::{Cursor, Refused};

const REFUSED: Refused = Refused::Layout("a morph target's packed movement");

/// How far each morph target of a level moves its vertices, packed for the graphics card, by its place in its mesh's list.
pub(crate) struct Packed<'a> {
    words: &'a [u8],
    // Each target's first batch and how many it has.
    targets: Vec<(usize, usize)>,
    steps: [f32; 2],
}

impl<'a> Packed<'a> {
    /// What a level's buffers keep of `targets` targets.
    pub(crate) fn read(c: &mut Cursor<'a>, targets: usize) -> Result<Packed<'a>, Refused> {
        let words = c.count()?;
        let words = c.take(words.checked_mul(4).ok_or(Refused::Short)?)?;
        let bounds = [c.list(16)?, c.list(16)?];
        let mut numbers = || (0..c.count()?).map(|_| c.u32().map(|n| n as usize)).collect::<Result<Vec<_>, Refused>>();
        let (first, count) = (numbers()?, numbers()?);
        let total = c.u32()? as usize;
        // Every list has one of each target, and no batch is two's.
        let mut end = 0;
        let apart = first.iter().zip(&count).all(|(&first, &count)| count == 0 || first >= std::mem::replace(&mut end, first.saturating_add(count)));
        if [bounds[0], bounds[1], first.len(), count.len()] != [targets; 4] || !apart || end > total {
            return Err(REFUSED);
        }
        Ok(Packed { words, targets: first.into_iter().zip(count).collect(), steps: [c.f32()?, c.f32()?] })
    }

    /// How far the target at `at` moves each of so many `vertices`.
    pub(crate) fn movement(&self, at: usize, vertices: u32) -> Result<Movement<'a>, Refused> {
        let (first, count) = self.targets[at];
        if count == 0 {
            return Ok(Movement::NONE);
        }
        let batches = self.words.as_chunks().0.get(first..first + count).ok_or(REFUSED)?;
        Movement::carded(batches, self.words, self.steps, vertices)
    }
}
