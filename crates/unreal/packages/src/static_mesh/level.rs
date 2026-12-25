// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::Reader;
use crate::bulk::{self, Place};
use crate::mesh::{Layout, Lod, Section};
use crate::{stripped, vertices};
use urtext_cursor::{Cursor, Refused};

const NO_ADJACENCY: u8 = 1;
const NO_REVERSED: u8 = 4;
const NO_RAYS: u8 = 8;

impl Reader<'_> {
    pub(super) fn level(&self, c: &mut Cursor) -> Result<Lod, Refused> {
        let stripped = stripped::read(c)?;
        let sections = (0..c.count()?).map(|_| self.section(c)).collect::<Result<Vec<Section>, Refused>>()?;
        if self.since(6) {
            self.bounds(c)?;
        }
        c.skip(4)?;
        let (cooked_out, inlined) = (c.bool()?, c.bool()?);
        let mut buffers = Place::Absent;
        if !stripped.rendering && !cooked_out {
            c.skip(if self.since(5) { 4 } else { 0 })?;
            buffers = if inlined { self.inlined(c, sections.len())? } else { self.streamed(c)? };
            c.skip(3 * 4)?;
        }
        Ok(Lod { sections, place: buffers, layout: Layout::Static })
    }

    pub(super) fn section(&self, c: &mut Cursor) -> Result<Section, Refused> {
        let slot = u16::try_from(c.i32()?).map_err(|_| Refused::Layout("a section's slot"))?;
        let first = c.u32()?;
        let count = c.u32()?.checked_mul(3).ok_or(Refused::Layout("a section's triangles"))?;
        let (base_vertex, last) = (c.u32()?, c.u32()?);
        // One of no triangle names a first and a last vertex, and draws none.
        let vertices = if count == 0 { Some(0) } else { last.checked_sub(base_vertex).and_then(|past| past.checked_add(1)) };
        let vertices = vertices.ok_or(Refused::Layout("a section's vertices"))?;
        c.skip(3 * 4)?;
        if self.package.departures().listed_sections {
            c.list(4)?;
        }
        c.skip(if self.since(1) { 4 + 4 } else { 4 })?;
        Ok(Section { slot, first, count, base_vertex, vertices, bones: Vec::new() })
    }

    // Passes over the buffers of a level of so many sections, and says where they lie.
    fn inlined(&self, c: &mut Cursor, sections: usize) -> Result<Place, Refused> {
        let from = c.at();
        let stripped = stripped::read(c)?;
        let vertices = vertices::read(c)?.count();
        vertices::colours(c, vertices)?;
        let holds = |bit: u8| stripped.class & bit == 0;
        let more = [holds(NO_REVERSED), holds(NO_REVERSED), !stripped.editor, self.release.is_none() && holds(NO_ADJACENCY)];
        for _ in 0..2 + more.into_iter().filter(|&held| held).count() {
            vertices::indices(c)?;
        }
        if holds(NO_RAYS) {
            c.skip(if self.since(6) { 6 * 4 } else { 0 })?;
            vertices::array(c, 0)?;
        }
        // How often each triangle is picked at random, in each section and in all of them.
        for _ in 0..=sections {
            c.list(4)?;
            c.list(4)?;
            c.skip(4)?;
        }
        Ok(Place::Uexp(self.at + from as u64, (c.at() - from) as u64))
    }

    // Where the buffers of a level streamed apart lie. Beside it are each one's element size, count and flags.
    fn streamed(&self, c: &mut Cursor) -> Result<Place, Refused> {
        let place = bulk::bulk(c, self.package, self.at)?;
        let (triangles, vertices, positions, colours) = (2 * 4, 4 * 4, 2 * 4, 2 * 4);
        let indices = 2 * 4 * if self.release.is_none() { 6 } else { 5 };
        c.skip(triangles + vertices + positions + colours + indices + if self.since(6) { 6 * 4 } else { 0 })?;
        Ok(place)
    }
}
