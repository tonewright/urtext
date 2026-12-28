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
#[non_exhaustive]
pub struct Channel<'b> {
    /// How each number is stored.
    pub format: NumberFormat,
    /// How many numbers a vertex has, 1 to 4.
    pub components: u8,
    // From the first vertex's numbers on, each `stride` bytes after the last.
    pub(crate) bytes: &'b [u8],
    pub(crate) stride: usize,
    pub(crate) vertices: u32,
}

impl<'b> Channel<'b> {
    /// Returns the numbers of vertex `n`, with 0 for those it does not have. `None` past the last vertex.
    pub fn floats(&self, n: u32) -> Option<[f32; 4]> {
        let of = self.raw(n)?;
        let one = |k: usize| f32::from(of[k]);
        let two = |k: usize| u16::from_le_bytes([of[2 * k], of[2 * k + 1]]);
        let four = |k: usize| [of[4 * k], of[4 * k + 1], of[4 * k + 2], of[4 * k + 3]];
        let signed = |n: f32, most: f32| (n / most).max(-1.0);
        Some(match self.format {
            NumberFormat::Float32 => self.each(|k| f32::from_le_bytes(four(k))),
            NumberFormat::Float16 => self.each(|k| half(two(k))),
            NumberFormat::Unorm8 => self.each(|k| one(k) / 255.0),
            NumberFormat::Snorm8 => self.each(|k| signed(f32::from(of[k] as i8), 127.0)),
            NumberFormat::Unorm16 => self.each(|k| f32::from(two(k)) / 65535.0),
            NumberFormat::Snorm16 => self.each(|k| signed(f32::from(two(k) as i16), 32767.0)),
            NumberFormat::Uint8 => self.each(one),
            NumberFormat::Sint8 => self.each(|k| f32::from(of[k] as i8)),
            NumberFormat::Uint16 => self.each(|k| f32::from(two(k))),
            NumberFormat::Sint16 => self.each(|k| f32::from(two(k) as i16)),
            NumberFormat::Uint32 => self.each(|k| u32::from_le_bytes(four(k)) as f32),
            NumberFormat::Sint32 => self.each(|k| i32::from_le_bytes(four(k)) as f32),
        })
    }

    // The numbers of vertex `n` as whole numbers. `None` also if they are not.
    pub(crate) fn whole(&self, n: u32) -> Option<[u32; 4]> {
        let of = self.raw(n)?;
        Some(match self.format {
            NumberFormat::Uint8 | NumberFormat::Sint8 => self.each(|k| of[k].into()),
            NumberFormat::Uint16 | NumberFormat::Sint16 => self.each(|k| u16::from_le_bytes([of[2 * k], of[2 * k + 1]]).into()),
            NumberFormat::Uint32 | NumberFormat::Sint32 => self.each(|k| u32::from_le_bytes([of[4 * k], of[4 * k + 1], of[4 * k + 2], of[4 * k + 3]])),
            _ => return None,
        })
    }

    fn raw(&self, n: u32) -> Option<&'b [u8]> {
        let at = (n < self.vertices).then(|| n as usize * self.stride)?;
        self.bytes.get(at..at + self.format.size() * usize::from(self.components))
    }

    fn each<T: Copy + Default>(&self, number: impl Fn(usize) -> T) -> [T; 4] {
        let mut all = [T::default(); 4];
        all.iter_mut().take(self.components.into()).enumerate().for_each(|(k, held)| *held = number(k));
        all
    }
}
