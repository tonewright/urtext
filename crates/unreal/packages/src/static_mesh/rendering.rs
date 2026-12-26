// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::{Reader, MOST_LEVELS};
use crate::{bulk, stripped, vertices};
use urtext_cursor::{Cursor, Refused};

const NO_DISTANCES: u8 = 1;
const NO_CARDS: u8 = 2;
const DISTANCE_MIPS: usize = 3;
const NODE_SLICES: usize = 4;

impl Reader<'_> {
    // Passes over all a mesh is rendered with beside its `levels`, and says whether Nanite draws it.
    pub(super) fn rendering(&self, c: &mut Cursor, levels: usize) -> Result<bool, Refused> {
        let mut nanite = false;
        if self.release.is_some() {
            nanite = self.nanite(c)?;
            if self.since(5) && c.bool()? {
                self.traced(c)?;
            }
            let stripped = stripped::read(c)?;
            if !stripped.rendering && stripped.class & NO_CARDS == 0 {
                self.each(c, levels, Self::cards)?;
            }
        }
        let stripped = stripped::read(c)?;
        if !stripped.rendering && stripped.class & NO_DISTANCES == 0 {
            self.each(c, levels, Self::distances)?;
        }
        self.bounds(c)?;
        c.skip(if self.since(6) { 1 } else { 4 })?;
        for _ in 0..MOST_LEVELS {
            if !c.bool()? {
                return Err(Refused::unsupported("a screen size not cooked"));
            }
            c.skip(4)?;
        }
        c.skip(if self.since(4) { 2 } else { 0 })?;
        Ok(nanite)
    }

    fn each(&self, c: &mut Cursor, levels: usize, held: fn(&Self, &mut Cursor) -> Result<(), Refused>) -> Result<(), Refused> {
        (0..levels).try_for_each(|_| if c.bool()? { held(self, c) } else { Ok(()) })
    }

    fn nanite(&self, c: &mut Cursor) -> Result<bool, Refused> {
        if stripped::read(c)?.rendering {
            return Ok(false);
        }
        c.skip(4)?;
        bulk::bulk(c, self.package, self.at)?;
        c.list(1)?;
        let pages = c.list(if self.since(3) { 5 * 4 } else { 6 * 4 })?;
        let node = 16 + 12 + 4 + 12 + 4 + match () {
            () if self.since(8) => 3 * 4,
            () if self.since(7) => 2 * 4,
            () => 4,
        };
        c.list(NODE_SLICES * node)?;
        c.list(4)?;
        c.list(if self.since(7) { 2 } else { 4 })?;
        if self.since(6) {
            c.list(12 * 4)?;
            if self.since(7) {
                // The bones an assembly's parts hang from and, from 5.8 on, those of its nodes, before its ranges of pages.
                (0..if self.since(8) { 3 } else { 2 }).try_for_each(|_| c.list(4).map(drop))?;
            }
            c.skip(7 * 4)?;
        }
        if !self.since(8) {
            c.list(2)?;
        }
        let precisions = if self.since(2) { 2 } else { 1 };
        let inputs = 4 + 4 + if self.since(6) { 0 } else { 2 + 2 };
        let counted = [(1, 4), (7, 8), (8, 4)].into_iter().filter(|&(minor, _)| self.since(minor)).map(|(_, size)| size).sum::<usize>();
        c.skip(4 + 4 * precisions + inputs + counted)?;
        Ok(pages != 0)
    }

    // The mesh rays are traced against.
    fn traced(&self, c: &mut Cursor) -> Result<(), Refused> {
        let stripped = stripped::read(c)?.rendering;
        c.skip(4)?;
        if stripped {
            return Ok(());
        }
        for _ in 0..c.count()? {
            let buffered = c.bool()?;
            if buffered {
                for _ in 0..c.count()? {
                    self.section(c)?;
                }
            }
            let traced = c.bool()?;
            if self.since(6) && c.bool()? {
                if buffered {
                    let vertices = vertices::read(c)?.count();
                    vertices::colours(c, vertices)?;
                    vertices::indices(c)?;
                }
                if traced {
                    vertices::array(c, 0)?;
                }
            } else {
                bulk::bulk(c, self.package, self.at)?;
            }
            if self.since(6) {
                let (buffers, tracing) = (4 + 2 * 4 + 4 * 4 + 2 * 4 + 2 * 4, 2 * 4 + 6 * 4);
                c.skip(if buffered { buffers } else { 0 })?;
                c.skip(if traced { tracing } else { 0 })?;
            }
        }
        Ok(())
    }

    fn cards(&self, c: &mut Cursor) -> Result<(), Refused> {
        (0..6).try_for_each(|_| self.package.real(c).map(drop))?;
        c.skip(1)?;
        let first = !self.since(1);
        c.skip(if first { 4 } else { 0 } + if self.since(2) { 4 } else { 0 })?;
        c.list(5 * 12 + 1 + usize::from(first)).map(drop)
    }

    fn distances(&self, c: &mut Cursor) -> Result<(), Refused> {
        let whole = |c: &mut Cursor, reals: usize| if self.since(4) { c.skip(4 * reals) } else { (0..reals).try_for_each(|_| self.package.real(c).map(drop)) };
        if self.release.is_none() && !self.package.departures().sparse_distances {
            c.list(1)?;
            return c.skip(3 * 4 + 6 * 4 + 1 + 2 * 4 + 3 * 4);
        }
        whole(c, 6)?;
        c.skip(1 + 4)?;
        for _ in 0..DISTANCE_MIPS {
            c.skip(3 * 4 + 4)?;
            whole(c, 3 + 3 + 2)?;
            c.skip(2 * 4)?;
        }
        c.list(1)?;
        bulk::bulk(c, self.package, self.at).map(drop)
    }
}
