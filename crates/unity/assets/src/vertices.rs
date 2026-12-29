// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use urtext_cursor::Refused;
use urtext_trees::Struct;

use crate::channel::{Channel, NumberFormat};
use crate::fields::Needs;

// The version of the engine's `VertexData` since which these numbers stand for these attributes and formats.
const VERSION: u16 = 3;
const CHANNELS: usize = 14;
const STREAMS: usize = 4;
const ALIGNED: usize = 16;

/// What the numbers of a [`Channel`] are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Attribute {
    /// The position.
    Position,
    /// The normal.
    Normal,
    /// The tangent, and 1 or -1 for the side of the bitangent.
    Tangent,
    /// The colour: red, green, blue and alpha.
    Colour,
    /// A set of texture coordinates, from 0 to 7. The first two numbers begin at the bottom left of a
    /// texture. A set may hold up to four, which a shader reads as it likes.
    Uv(u8),
    /// The weights of the bones that move it.
    Weights,
    /// Those bones, as indices in the mesh's bones.
    Bones,
}

impl Attribute {
    // In the order in which a mesh lists its channels.
    fn all() -> impl Iterator<Item = Attribute> {
        let first = [Attribute::Position, Attribute::Normal, Attribute::Tangent, Attribute::Colour];
        first.into_iter().chain((0..8).map(Attribute::Uv)).chain([Attribute::Weights, Attribute::Bones])
    }

    fn index(self) -> Option<usize> {
        match self {
            Attribute::Position => Some(0),
            Attribute::Normal => Some(1),
            Attribute::Tangent => Some(2),
            Attribute::Colour => Some(3),
            Attribute::Uv(set) => (set < 8).then(|| 4 + usize::from(set)),
            Attribute::Weights => Some(12),
            Attribute::Bones => Some(13),
        }
    }
}

/// A bone that moves a vertex, and its weight.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Influence {
    /// The bone's index in the mesh's bones. It may be past the last, as the file is not checked for it.
    pub bone: u32,
    /// The weight, from 0 to 1.
    pub weight: f32,
}

/// A part of the bytes of a mesh's vertices, which the engine gives the graphics card as a buffer of its own.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Stream<'b> {
    /// What it holds of every vertex, at least one. They are in the order of [`Attribute`], which may not be that of their bytes.
    pub attributes: Vec<Attribute>,
    /// Its bytes, with the padding after each vertex, but not that between two streams.
    pub bytes: &'b [u8],
}

/// How a mesh stores its vertices.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Layout {
    count: u32,
    channels: [Option<Laid>; CHANNELS],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Laid {
    stream: usize,
    offset: usize,
    format: NumberFormat,
    components: u8,
}

impl Laid {
    fn end(&self) -> usize {
        self.offset + self.format.size() * usize::from(self.components)
    }
}

impl Layout {
    pub(crate) fn read(data: &Struct) -> Result<Layout, Refused> {
        if data.version() != VERSION {
            return Err(Refused::Unsupported(format!("a mesh whose vertices are of version {}", data.version()).into()));
        }
        let (count, mut channels) = (data.number("m_VertexCount")?, [None; CHANNELS]);
        for (n, channel) in data.parts("m_Channels")?.enumerate() {
            let channel = channel?;
            let byte = |name| channel.number(name).and_then(|n| u8::try_from(n).map_err(|_| Refused::Malformed(name)));
            let (stream, offset, format) = (byte("stream")?.into(), byte("offset")?.into(), byte("format")?);
            // The high bits are set where the engine added a number to fill four bytes.
            let components = byte("dimension")? & 15;
            if components == 0 {
                continue;
            }
            let format = NumberFormat::numbered(format).ok_or_else(|| Refused::Unsupported(format!("a mesh with vertices of format {format}").into()))?;
            let laid = Laid { stream, offset, format, components };
            *channels.get_mut(n).filter(|_| components <= 4 && stream < STREAMS).ok_or(Refused::Malformed("m_Channels"))? = Some(laid);
        }
        // Without a channel nothing bounds the number of vertices.
        if count > 0 && channels.iter().all(Option::is_none) {
            return Err(Refused::Malformed("m_Channels"));
        }
        Ok(Layout { count, channels })
    }

    pub(crate) fn count(&self) -> u32 {
        self.count
    }

    pub(crate) fn vertices<'b>(&self, bytes: &'b [u8]) -> Result<Vertices<'b>, Refused> {
        let (mut streams, mut end) = ([(&[][..], 0); STREAMS], 0_usize);
        for (n, stream) in streams.iter_mut().enumerate() {
            // The engine pads each vertex to four bytes.
            let stride = self.channels.iter().flatten().filter(|laid| laid.stream == n).map(Laid::end).max().unwrap_or(0).next_multiple_of(4);
            if stride > 0 {
                let start = end.next_multiple_of(ALIGNED);
                end = (self.count as usize).checked_mul(stride).and_then(|size| size.checked_add(start)).ok_or(Refused::Malformed("m_VertexData"))?;
                *stream = (bytes.get(start..end).ok_or(Refused::Malformed("m_VertexData"))?, stride);
            }
        }
        let channel = |laid: Laid| {
            let (bytes, stride) = streams[laid.stream];
            Channel { format: laid.format, components: laid.components, bytes: bytes.get(laid.offset..).unwrap_or_default(), stride, vertices: self.count, stream: laid.stream }
        };
        Ok(Vertices { count: self.count, channels: self.channels.map(|laid| laid.map(channel)), streams: streams.map(|(bytes, _)| bytes) })
    }
}

/// The vertices of a mesh, in the engine's left-handed space with Y up.
#[derive(Clone, Copy, Debug)]
pub struct Vertices<'b> {
    count: u32,
    channels: [Option<Channel<'b>>; CHANNELS],
    streams: [&'b [u8]; STREAMS],
}

impl<'b> Vertices<'b> {
    /// The number of vertices.
    pub fn count(&self) -> u32 {
        self.count
    }

    /// Returns the streams that the vertices lie in, in the order of their bytes.
    pub fn streams(&self) -> impl Iterator<Item = Stream<'b>> + use<'_, 'b> {
        self.streams.iter().enumerate().filter_map(|(n, &bytes)| {
            let within = |&attribute: &Attribute| self.channel(attribute).is_some_and(|channel| channel.stream == n);
            let attributes: Vec<_> = Attribute::all().filter(within).collect();
            (!attributes.is_empty()).then_some(Stream { attributes, bytes })
        })
    }

    /// Returns the numbers that every vertex has for `attribute`, if they have any.
    pub fn channel(&self, attribute: Attribute) -> Option<Channel<'b>> {
        self.channels[attribute.index()?]
    }

    /// Returns the position of vertex `n`, or `None` past the last vertex.
    pub fn position(&self, n: u32) -> Option<[f32; 3]> {
        self.three(Attribute::Position, n)
    }

    /// Returns the normal of vertex `n`, or `None` if there is no such vertex or the mesh has no normals.
    pub fn normal(&self, n: u32) -> Option<[f32; 3]> {
        self.three(Attribute::Normal, n)
    }

    /// Returns the tangent of vertex `n` and the side of its bitangent, or `None` if there is no such vertex or the mesh has no
    /// tangents.
    pub fn tangent(&self, n: u32) -> Option<[f32; 4]> {
        self.channel(Attribute::Tangent)?.floats(n)
    }

    /// Returns the red, green, blue and alpha of vertex `n`, or `None` if there is no such vertex or the mesh has no colours.
    pub fn colour(&self, n: u32) -> Option<[f32; 4]> {
        self.channel(Attribute::Colour)?.floats(n)
    }

    /// Returns the coordinates of vertex `n` in the set numbered `set`, from the bottom left of the texture, or `None` if there
    /// is no such vertex or set.
    pub fn uv(&self, n: u32, set: u8) -> Option<[f32; 2]> {
        self.channel(Attribute::Uv(set))?.floats(n).map(|[u, v, ..]| [u, v])
    }

    /// Returns the bones that move vertex `n`, at most four, without those of no weight. Yields nothing if there is no such
    /// vertex or no bone moves the mesh.
    pub fn influences(&self, n: u32) -> impl Iterator<Item = Influence> + use<> {
        let bones = self.channel(Attribute::Bones);
        let weights = match self.channel(Attribute::Weights) {
            Some(weights) => weights.floats(n),
            // A mesh of one bone a vertex states no weight.
            None => Some([1.0, 0.0, 0.0, 0.0]),
        };
        let held = bones.and_then(|bones| Some((bones.whole(n)?, bones.components))).zip(weights);
        let ((bones, components), weights) = held.unwrap_or_default();
        (0..usize::from(components)).map(move |k| Influence { bone: bones[k], weight: weights[k] }).filter(|influence| influence.weight > 0.0)
    }

    fn three(&self, attribute: Attribute, n: u32) -> Option<[f32; 3]> {
        self.channel(attribute)?.floats(n).map(|[x, y, z, _]| [x, y, z])
    }
}
