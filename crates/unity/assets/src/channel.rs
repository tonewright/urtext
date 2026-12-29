// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use urtext_cursor::half;

/// How each number of a [`Channel`] is stored. A normalized number is an integer that stands for a fraction of its largest
/// value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum NumberFormat {
    /// A float of four bytes.
    Float32,
    /// A float of two bytes.
    Float16,
    /// A normalized byte, from 0 to 1.
    Unorm8,
    /// A signed normalized byte, from -1 to 1.
    Snorm8,
    /// A normalized number of two bytes, from 0 to 1.
    Unorm16,
    /// A signed normalized number of two bytes, from -1 to 1.
    Snorm16,
    /// A byte.
    Uint8,
    /// A signed byte.
    Sint8,
    /// An integer of two bytes.
    Uint16,
    /// A signed integer of two bytes.
    Sint16,
    /// An integer of four bytes.
    Uint32,
    /// A signed integer of four bytes.
    Sint32,
}

impl NumberFormat {
    // In the order of the numbers by which the engine names them.
    const ALL: [Self; 12] = [Self::Float32, Self::Float16, Self::Unorm8, Self::Snorm8, Self::Unorm16, Self::Snorm16, Self::Uint8, Self::Sint8, Self::Uint16, Self::Sint16, Self::Uint32, Self::Sint32];

    pub(crate) fn numbered(n: u8) -> Option<Self> {
        Self::ALL.get(usize::from(n)).copied()
    }

    /// The size of a number in bytes.
    pub fn size(self) -> usize {
        match self {
            Self::Unorm8 | Self::Snorm8 | Self::Uint8 | Self::Sint8 => 1,
            Self::Float16 | Self::Unorm16 | Self::Snorm16 | Self::Uint16 | Self::Sint16 => 2,
            Self::Float32 | Self::Uint32 | Self::Sint32 => 4,
        }
    }
}

/// One kind of number that every vertex has, such as its position: up to four numbers a vertex.
#[derive(Clone, Copy, Debug)]
pub struct Channel<'b> {
    pub(crate) format: NumberFormat,
    pub(crate) components: u8,
    // From the first vertex's numbers on, each `stride` bytes after the last.
    pub(crate) bytes: &'b [u8],
    pub(crate) stride: usize,
    pub(crate) vertices: u32,
    pub(crate) stream: usize,
}

impl Channel<'_> {
    /// How each number is stored.
    pub fn format(&self) -> NumberFormat {
        self.format
    }

    /// How many numbers a vertex has, 1 to 4.
    pub fn components(&self) -> u8 {
        self.components
    }

    /// Returns the numbers of vertex `n`, with 0 for those it does not have. `None` past the last vertex.
    /// To read all vertices, [`Channel::fill`] is faster.
    pub fn floats(&self, n: u32) -> Option<[f32; 4]> {
        let mut all = [[0.0; 4]];
        self.fill(n, &mut all).then_some(all[0])
    }

    /// Puts the numbers of the vertices from `first` on in `out`, one vertex in each, with 0 for those they do not have. Returns
    /// `false`, and leaves `out` as it was, if it is longer than the vertices that are left.
    #[must_use]
    pub fn fill(&self, first: u32, out: &mut [[f32; 4]]) -> bool {
        let signed = |n: f32, most: f32| (n / most).max(-1.0);
        match self.format {
            NumberFormat::Float32 => self.each(first, out, f32::from_le_bytes),
            NumberFormat::Float16 => self.each(first, out, |of| half(u16::from_le_bytes(of))),
            NumberFormat::Unorm8 => self.each(first, out, |[of]| f32::from(of) / 255.0),
            NumberFormat::Snorm8 => self.each(first, out, |of| signed(i8::from_le_bytes(of).into(), 127.0)),
            NumberFormat::Unorm16 => self.each(first, out, |of| f32::from(u16::from_le_bytes(of)) / 65535.0),
            NumberFormat::Snorm16 => self.each(first, out, |of| signed(i16::from_le_bytes(of).into(), 32767.0)),
            NumberFormat::Uint8 => self.each(first, out, |[of]| of.into()),
            NumberFormat::Sint8 => self.each(first, out, |of| i8::from_le_bytes(of).into()),
            NumberFormat::Uint16 => self.each(first, out, |of| u16::from_le_bytes(of).into()),
            NumberFormat::Sint16 => self.each(first, out, |of| i16::from_le_bytes(of).into()),
            NumberFormat::Uint32 => self.each(first, out, |of| u32::from_le_bytes(of) as f32),
            NumberFormat::Sint32 => self.each(first, out, |of| i32::from_le_bytes(of) as f32),
        }
    }

    // The numbers of vertex `n` as whole numbers. `None` also if they are not.
    pub(crate) fn whole(&self, n: u32) -> Option<[u32; 4]> {
        let mut all = [[0; 4]];
        let filled = match self.format {
            NumberFormat::Uint8 | NumberFormat::Sint8 => self.each(n, &mut all, |[of]| of.into()),
            NumberFormat::Uint16 | NumberFormat::Sint16 => self.each(n, &mut all, |of| u16::from_le_bytes(of).into()),
            NumberFormat::Uint32 | NumberFormat::Sint32 => self.each(n, &mut all, u32::from_le_bytes),
            _ => false,
        };
        filled.then_some(all[0])
    }

    // `N` is the size of one number.
    fn each<T: Copy + Default, const N: usize>(&self, first: u32, out: &mut [[T; 4]], number: impl Fn([u8; N]) -> T) -> bool {
        if out.len() > self.vertices.saturating_sub(first) as usize {
            return false;
        }
        if out.is_empty() {
            return true;
        }
        let vertices = self.bytes[first as usize * self.stride..].chunks(self.stride).zip(out);
        match self.components {
            1 => decode::<T, N, 1>(vertices, number),
            2 => decode::<T, N, 2>(vertices, number),
            3 => decode::<T, N, 3>(vertices, number),
            _ => decode::<T, N, 4>(vertices, number),
        }
        true
    }
}

fn decode<'a, T: Copy + Default + 'a, const N: usize, const COMPONENTS: usize>(vertices: impl Iterator<Item = (&'a [u8], &'a mut [T; 4])>, number: impl Fn([u8; N]) -> T) {
    for (of, out) in vertices {
        let of = of[..N * COMPONENTS].as_chunks().0;
        *out = std::array::from_fn(|k| if k < COMPONENTS { number(of[k]) } else { T::default() });
    }
}
