// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::five::name;
use crate::{nameless, W};

/// Where a level of a [`StillMesh`] keeps its buffers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StillBuffers {
    /// Written where the level is.
    Inline,
    /// In the `.ubulk`, from its start: this payload, or before 5.2 its own header.
    Apart(u32),
    /// Nowhere: the platform it was cooked for draws no such level.
    CookedOut,
    /// Nowhere: the cook was a server's, which draws nothing.
    Server,
}

/// A fixture `UStaticMesh`, as a release of the engine cooks one.
#[derive(Clone, Debug)]
pub struct StillMesh {
    /// Which of Unreal 5's releases; none for Unreal 4.26 and 4.27.
    pub release: Option<u8>,
    /// Where each level's buffers are.
    pub levels: Vec<StillBuffers>,
    /// Whether it has everything a mesh may have beside its levels and their buffers, each of them the finer of its kinds; none of it
    /// otherwise.
    pub whole: bool,
    /// What a level's buffers are left without where it is whole: bit 1 what Unreal 4 tessellates by, 4 the reversed indices, 8 the
    /// structure rays are traced through.
    pub without: u8,
    /// How many of Nanite's pages it has, where it is whole and an Unreal 5 wrote it.
    pub pages: u32,
    /// Whether the engine departs, in all the ways a static mesh is read in. Its properties say that its body is apart, and distances
    /// follow what it is rendered with, only where it is whole.
    pub departing: bool,
}

/// The properties of the mappings [`five_mappings`](crate::five_mappings) by which a departing [`StillMesh`] says that its body
/// is apart and that distances may follow.
pub const STILL_DEPARTS: [&str; 2] = ["BodyApart", "Distanced"];

impl StillMesh {
    /// As a release of the engine cooks one of these levels: with nothing beside them, not departing.
    pub fn plain(release: Option<u8>, levels: &[StillBuffers]) -> StillMesh {
        StillMesh { release, levels: levels.to_vec(), whole: false, without: 0, pages: 1, departing: false }
    }

    // Whether a server's cook left out everything drawn.
    fn server(&self) -> bool {
        self.levels.iter().all(|&place| place == StillBuffers::Server)
    }

    fn since(&self, minor: u8) -> bool {
        self.release >= Some(minor)
    }

    fn reals(&self, w: &mut W, count: usize) {
        w.zeros(if self.release.is_some() { 8 } else { 4 } * count);
    }

    /// The export's bytes: slots `MI_Hair`, in the material of the package's first import, and `MI_Face`; in each level a section
    /// of `MI_Face` drawing a triangle of three vertices and one of `MI_Hair` drawing none.
    pub fn bytes(&self) -> Vec<u8> {
        let mut w = W::default();
        if self.departing {
            w.0.extend(nameless(&[(0, false), (1, false)]));
            w.u8(self.whole.into()).u8(1);
        } else {
            w.0.extend(nameless(&[(0, true)]));
        }
        w.i32(0).u8(1).u8(0).i32(1);
        w.zeros(if self.departing && self.whole { 0 } else { 4 }).zeros(4 + 16).i32(2).i32(-1).i32(-1);
        w.i32(self.levels.len() as i32);
        self.levels.iter().for_each(|&place| self.level(&mut w, place));
        w.u8(self.levels.len() as u8);
        self.beside(&mut w);
        if self.departing {
            w.i32(self.whole.into()).zeros(if self.whole { 64 } else { 0 });
        }
        if self.release.is_none() {
            w.i32(self.whole.into());
            w.0.extend(if self.whole { [&3u32.to_le_bytes()[..], &[0; 36], &3u32.to_le_bytes(), &[0; 6]].concat() } else { vec![] });
        }
        w.i32(0).i32(2);
        for (slot, material) in [("MI_Hair", -1), ("MI_Face", 0)] {
            w.i32(material);
            name(&mut w, slot);
            w.i32(1).i32(0).zeros(16).zeros(if self.since(6) { 4 } else { 0 });
        }
        w.0
    }

    fn section(&self, w: &mut W, slot: i32, triangles: u32, last: u32) {
        w.i32(slot).u32(0).u32(triangles).u32(0).u32(last).i32(1).i32(1).i32(0);
        if self.departing {
            w.i32(2).zeros(8);
        }
        w.i32(1).zeros(if self.since(1) { 4 } else { 0 });
    }

    fn level(&self, w: &mut W, place: StillBuffers) {
        w.u8(if place == StillBuffers::Server { 3 } else { 1 }).u8(0).i32(2);
        self.section(w, 1, 1, 2);
        self.section(w, 0, 0, 0);
        self.reals(w, if self.since(6) { 7 } else { 0 });
        w.f32(0.5).i32((place == StillBuffers::CookedOut).into()).i32((place == StillBuffers::Inline).into());
        if matches!(place, StillBuffers::CookedOut | StillBuffers::Server) {
            return;
        }
        w.zeros(if self.since(5) { 4 } else { 0 });
        let buffers = self.level_buffers();
        let raw = if self.since(6) { 24 } else { 0 };
        match place {
            StillBuffers::Apart(n) => {
                self.payload(w, n, buffers.len() as u32);
                w.zeros(4 * 2 + 4 * 4 + 4 * 4 + 4 * if self.release.is_none() { 12 } else { 10 } + raw);
            }
            _ => w.0.extend(buffers),
        }
        w.zeros(12);
    }

    fn payload(&self, w: &mut W, n: u32, len: u32) {
        match self.since(2) {
            true => w.u32(n),
            false => w.u32(0x1_0100).u32(len).u32(len).u64(0),
        };
    }

    fn unpaid(&self, w: &mut W) {
        match self.since(2) {
            true => w.i32(-1),
            false => w.u32(0x20).zeros(4 + 4 + 8),
        };
    }

    /// A level's buffers: indices 2, 1, 0; vertices at 0, 1 and 2 along x, the bytes of their tangents and normals counted from
    /// 1, of their texture coordinates from 101 and, where it is whole, of their colours from 201. Where it is whole its indices are of four bytes and
    /// its vectors and coordinates are the longer ones, two coordinates a vertex; otherwise there is one, with a fourth vertex's after.
    pub fn level_buffers(&self) -> Vec<u8> {
        let mut w = W::default();
        w.u8(if self.whole { 0 } else { 1 });
        let without = if self.whole { self.without } else { 1 | 4 | 8 };
        w.u8(without);
        w.i32(12).i32(3).i32(12).i32(3);
        (0..3).for_each(|x| _ = w.f32(x as f32).f32(0.0).f32(0.0));
        let counted = |w: &mut W, from: u8, size: usize, count: usize| {
            w.i32(size as i32).i32(count as i32);
            (0..size * count).for_each(|n| _ = w.u8(from.wrapping_add(n as u8)));
        };
        let whole = i32::from(self.whole);
        w.u8(1).u8(0).i32(1 + whole).i32(3).i32(whole).i32(whole);
        counted(&mut w, 1, if self.whole { 16 } else { 8 }, 3);
        counted(&mut w, 101, if self.whole { 8 } else { 4 }, if self.whole { 6 } else { 4 });
        w.u8(1).u8(0);
        match self.whole {
            true => {
                w.i32(4).i32(3);
                counted(&mut w, 201, 4, 3);
            }
            false => _ = w.i32(0).i32(0),
        }
        // Its own, two reversed and one of its depth, its wireframe and what Unreal 4 tessellates it by.
        let held = |bit: u8| usize::from(without & bit == 0);
        for _ in 0..2 + 2 * held(4) + usize::from(self.whole) + if self.release.is_none() { held(1) } else { 0 } {
            w.i32(whole).i32(1).i32(if self.whole { 12 } else { 6 });
            [2u16, 1, 0].iter().for_each(|&index| _ = if self.whole { w.u32(index.into()) } else { w.u16(index) });
            w.i32(0);
        }
        if held(8) != 0 {
            w.zeros(if self.since(6) { 24 } else { 0 }).i32(1).i32(5).zeros(5);
        }
        for held in [1, 0, 1] {
            let held = held * whole;
            w.i32(held).zeros(4 * held as usize).i32(held).zeros(4 * held as usize).f32(1.0);
        }
        w.0
    }

    fn beside(&self, w: &mut W) {
        let left_out = u8::from(!self.whole);
        // A server's cook marks what it left out of what every class keeps, and not of this one.
        let (every, left_out, drawn) = if self.server() { (3, 0, false) } else { (1, left_out, self.whole) };
        if self.release.is_some() {
            self.nanite(w);
            if self.since(5) {
                w.i32(self.whole.into());
                if self.whole {
                    self.traced(w, drawn);
                }
            }
            w.u8(every).u8(2 * left_out);
            for held in (0..self.levels.len()).filter(|_| drawn).map(|n| n == 0) {
                w.i32(held.into());
                if held {
                    let first = !self.since(1);
                    self.reals(w, 6);
                    w.u8(1).zeros(if first { 4 } else { 0 }).zeros(if self.since(2) { 4 } else { 0 }).i32(2).zeros(2 * if first { 62 } else { 61 });
                }
            }
        }
        w.u8(every).u8(left_out);
        for held in (0..self.levels.len()).filter(|_| drawn).map(|n| n == 0) {
            w.i32(held.into());
            if held {
                self.distances(w);
            }
        }
        self.reals(w, 7);
        w.zeros(if self.since(6) { 1 } else { 4 });
        (0..8).for_each(|_| _ = w.i32(1).f32(0.25));
        w.zeros(if self.since(4) { 2 } else { 0 });
    }

    fn distances(&self, w: &mut W) {
        if self.release.is_none() && !self.departing {
            w.i32(7).zeros(7).zeros(12 + 25 + 8 + 12);
            return;
        }
        let reals = |w: &mut W, count| if self.since(4) { _ = w.zeros(4 * count) } else { self.reals(w, count) };
        reals(w, 6);
        w.u8(1).i32(0);
        for _ in 0..3 {
            w.zeros(12 + 4);
            reals(w, 8);
            w.zeros(8);
        }
        w.i32(9).zeros(9);
        self.unpaid(w);
    }

    fn nanite(&self, w: &mut W) {
        if !self.whole || self.server() {
            w.u8(1 | 2).u8(0);
            return;
        }
        w.u8(1).u8(0).u32(1);
        self.unpaid(w);
        let node = 4 * match self.release {
            Some(8) => 60,
            Some(7) => 56,
            _ => 52,
        };
        w.i32(3).zeros(3).u32(self.pages).zeros(self.pages as usize * if self.since(3) { 20 } else { 24 }).i32(1).zeros(node).i32(2).zeros(8);
        w.i32(3).zeros(3 * if self.since(7) { 2 } else { 4 });
        if self.since(6) {
            w.i32(1).zeros(48);
            // What bones move, and then its pages.
            for held in (0..if self.since(8) { 3 } else if self.since(7) { 2 } else { 0 }).rev().map(|n| i32::from(n == 0)) {
                w.i32(held).zeros(4 * held as usize);
            }
            w.zeros(28);
        }
        if !self.since(8) {
            w.i32(5).zeros(10);
        }
        w.zeros(4 + 4 + if self.since(2) { 4 } else { 0 } + 8 + if self.since(6) { 0 } else { 4 });
        w.zeros(if self.since(1) { 4 } else { 0 } + if self.since(7) { 8 } else { 0 } + if self.since(8) { 4 } else { 0 });
    }

    // Two levels rays are traced against: one with buffers and a structure of its own, and one of the mesh's.
    fn traced(&self, w: &mut W, drawn: bool) {
        w.u8(if drawn { 1 } else { 3 }).u8(0).i32(0);
        if !drawn {
            return;
        }
        w.i32(2);
        for own in [true, false] {
            w.i32(own.into());
            if own {
                w.i32(1);
                self.section(w, 0, 1, 2);
            }
            w.i32(own.into());
            if self.since(6) {
                w.i32(own.into());
            }
            if self.since(6) && own {
                w.i32(12).i32(1).i32(12).i32(1).zeros(12);
                w.u8(1).u8(0).i32(1).i32(1).i32(0).i32(0).i32(8).i32(1).zeros(8).i32(4).i32(1).zeros(4);
                w.u8(1).u8(0).i32(0).i32(0).i32(0).i32(1).i32(2).zeros(2).i32(0);
                w.i32(1).i32(3).zeros(3);
            } else {
                self.unpaid(w);
            }
            if self.since(6) {
                w.zeros(if own { 44 + 32 } else { 0 });
            }
        }
    }
}
