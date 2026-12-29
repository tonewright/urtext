// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use urtext_cursor::Refused;
use urtext_fields::Fields;
use urtext_packages::{Body, Place};

use super::{bounds, Reader};
use crate::mesh::{Layout, Lod, Section, RAYS_HEADER};
use crate::{stripped, vertices};

const NO_ADJACENCY: u8 = 1;
const NO_REVERSED: u8 = 4;
const NO_RAYS: u8 = 8;

impl Reader {
    pub(super) fn level(&self, c: &mut Body) -> Result<Lod, Refused> {
        let stripped = stripped::read(c)?;
        let sections = (0..c.count()?).map(|_| self.section(c)).collect::<Result<Vec<Section>, Refused>>()?;
        if self.since(6) {
            bounds(c)?;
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

    pub(super) fn section(&self, c: &mut Body) -> Result<Section, Refused> {
        let slot = u16::try_from(c.i32()?).map_err(|_| Refused::Malformed("a section's slot"))?;
        let first = c.u32()?;
        let count = c.u32()?.checked_mul(3).ok_or(Refused::Malformed("a section's triangles"))?;
        let (base_vertex, last) = (c.u32()?, c.u32()?);
        // A section without triangles still states a first and a last vertex.
        let vertices = if count == 0 { Some(0) } else { last.checked_sub(base_vertex).and_then(|past| past.checked_add(1)) };
        let vertices = vertices.ok_or(Refused::Malformed("a section's vertices"))?;
        c.skip(3 * 4)?;
        if c.departures().listed_sections {
            c.list(4)?;
        }
        c.skip(if self.since(1) { 4 + 4 } else { 4 })?;
        Ok(Section { slot, first, count, base_vertex, vertices, bones: Vec::new() })
    }

    fn inlined(&self, c: &mut Body, sections: usize) -> Result<Place, Refused> {
        let (place, from) = (c.place(), c.at());
        let stripped = stripped::read(c)?;
        let vertices = vertices::read(c)?.count();
        vertices::colours(c, vertices)?;
        let holds = |bit: u8| stripped.class & bit == 0;
        let more = [holds(NO_REVERSED), holds(NO_REVERSED), !stripped.editor, self.release.is_none() && holds(NO_ADJACENCY)];
        for _ in 0..2 + more.into_iter().filter(|&held| held).count() {
            vertices::indices(c)?;
        }
        if holds(NO_RAYS) {
            c.skip(if self.since(6) { RAYS_HEADER } else { 0 })?;
            vertices::array(c, 0)?;
        }
        // The tables that the engine picks random triangles by: one for each section and one for the whole level.
        for _ in 0..=sections {
            c.list(4)?;
            c.list(4)?;
            c.skip(4)?;
        }
        Ok(Place::Uexp(place, (c.at() - from) as u64))
    }

    // The element size, count and flags of each buffer follow the place.
    fn streamed(&self, c: &mut Body) -> Result<Place, Refused> {
        let place = c.bulk()?;
        let triangles = 2 * 4;
        let indices = 2 * 4 * if self.release.is_none() { 6 } else { 5 };
        c.skip(triangles + vertices::DESCRIBED + indices + if self.since(6) { RAYS_HEADER } else { 0 })?;
        Ok(place)
    }
}
