// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::movement::{Movement, REFUSED};
use urtext_cursor::{Cursor, Refused};

// The movement of a level's morph targets as packed for the GPU, by their order in the mesh's list.
pub(crate) struct Packed<'a> {
    words: &'a [u8],
    // The first batch of each target, and how many it has.
    targets: Vec<(usize, usize)>,
    steps: [f32; 2],
}

impl<'a> Packed<'a> {
    pub(crate) fn read(c: &mut Cursor<'a>, targets: usize) -> Result<Packed<'a>, Refused> {
        let words = c.elements(4)?.1;
        let bounds = [c.list(16)?, c.list(16)?];
        let mut numbers = || (0..c.count()?).map(|_| c.u32().map(|n| n as usize)).collect::<Result<Vec<_>, Refused>>();
        let (first, count) = (numbers()?, numbers()?);
        let total = c.u32()? as usize;
        // Each list has one entry per target, and no two targets share a batch.
        let mut end = 0;
        let apart = first.iter().zip(&count).all(|(&first, &count)| count == 0 || first >= std::mem::replace(&mut end, first.saturating_add(count)));
        if [bounds[0], bounds[1], first.len(), count.len()] != [targets; 4] || !apart || end > total {
            return Err(REFUSED);
        }
        Ok(Packed { words, targets: first.into_iter().zip(count).collect(), steps: [c.f32()?, c.f32()?] })
    }

    pub(crate) fn movement(&self, at: usize, vertices: u32) -> Result<Movement<'a>, Refused> {
        let (first, count) = self.targets[at];
        if count == 0 {
            return Ok(Movement::NONE);
        }
        let batches = self.words.as_chunks().0.get(first..first + count).ok_or(REFUSED)?;
        Movement::carded(batches, self.words, self.steps, vertices)
    }
}
