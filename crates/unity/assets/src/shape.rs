// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use urtext_cursor::Refused;

use crate::fields::{floats, Needs};

// A position, a normal and a tangent of three floats each, and the vertex.
const MOVED: usize = 40;

/// A blend shape: it moves some vertices of a mesh, as for a smile.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Shape<'v> {
    /// Its name.
    pub name: &'v str,
    /// The CRC-32 of its name, by which the [track](crate::Moves::Shape) of an animation names it.
    pub hash: u32,
    /// Its frames, by growing weight. Most have one.
    pub frames: Vec<Frame<'v>>,
}

/// How far a [`Shape`] moves the vertices at one weight. Between two frames the engine mixes both.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Frame<'v> {
    /// The weight at which the vertices are moved this far, 100 for most.
    pub weight: f32,
    /// Whether it moves normals.
    pub normals: bool,
    /// Whether it moves tangents.
    pub tangents: bool,
    moved: &'v [[u8; MOVED]],
}

/// How far a [`Frame`] moves one vertex.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Moved {
    /// The vertex.
    pub vertex: u32,
    /// The offset added to its position.
    pub position: [f32; 3],
    /// The offset added to its normal.
    pub normal: [f32; 3],
    /// The offset added to its tangent.
    pub tangent: [f32; 3],
}

impl<'v> Frame<'v> {
    /// The number of vertices it moves.
    pub fn len(&self) -> usize {
        self.moved.len()
    }

    /// Whether it moves no vertex.
    pub fn is_empty(&self) -> bool {
        self.moved.is_empty()
    }

    /// Returns each vertex it moves, and how far. A vertex may be past the mesh's last, as the file is not checked for it.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = Moved> + use<'v> {
        self.moved.iter().map(|held| Moved {
            vertex: u32::from_le_bytes([held[36], held[37], held[38], held[39]]),
            position: floats(&held[..12]),
            normal: floats(&held[12..24]),
            tangent: floats(&held[24..36]),
        })
    }
}

// The frames of all shapes lie one after another, as do the vertices of all frames. Without that rule a small file could
// repeat its frames in every shape.
pub(crate) fn shapes<'v>(object: &impl Needs<'v>) -> Result<Vec<Shape<'v>>, Refused> {
    let held = object.part("m_Shapes")?;
    let (mut vertices, weights) = (held.packed::<MOVED>("vertices")?, held.packed::<4>("fullWeights")?);
    let (all, mut frames) = (vertices.len(), Vec::new());
    for (n, frame) in held.parts("shapes")?.enumerate() {
        let frame = frame?;
        let (first, count) = (frame.number("firstVertex")? as usize, frame.number("vertexCount")? as usize);
        let at = all - vertices.len();
        let own = |gap| vertices.get(gap..)?.split_at_checked(count);
        let (moved, rest) = if count == 0 { (&[][..], vertices) } else { first.checked_sub(at).and_then(own).ok_or(Refused::Malformed("vertexCount"))? };
        vertices = rest;
        let weight = weights.get(n).ok_or(Refused::Malformed("fullWeights"))?;
        frames.push(Frame { weight: f32::from_le_bytes(*weight), normals: frame.flag("hasNormals")?, tangents: frame.flag("hasTangents")?, moved });
    }
    let (mut shapes, mut next) = (Vec::new(), 0);
    for shape in held.parts("channels")? {
        let shape = shape?;
        let (first, count) = (shape.number("frameIndex")? as usize, shape.number("frameCount")? as usize);
        let own = first.checked_add(count).filter(|_| first == next).and_then(|end| frames.get(first..end)).ok_or(Refused::Malformed("frameIndex"))?;
        next += count;
        let name = shape.text("name")?;
        shapes.push(Shape { name, hash: crc32fast::hash(name.as_bytes()), frames: own.to_vec() });
    }
    Ok(shapes)
}
