// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

/// How the pixels of a [`Texture`](crate::Texture) are stored. A name lists the parts of a pixel from its first byte on, and
/// their bits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum PixelFormat {
    /// Alpha of 8 bits.
    A8,
    /// Red of 8 bits.
    R8,
    /// Red of 16 bits.
    R16,
    /// Red and green.
    Rg8,
    /// Red and green.
    Rg16,
    /// Red, green and blue.
    Rgb8,
    /// Red, green and blue.
    Rgb16,
    /// Red, green, blue and alpha.
    Rgba8,
    /// Red, green, blue and alpha.
    Rgba16,
    /// Alpha, red, green and blue.
    Argb8,
    /// Blue, green, red and alpha.
    Bgra8,
    /// A word of 16 bits: from the lowest, blue, green, red and alpha of 4 bits each (Unity's `ARGB4444`).
    Bgra4,
    /// A word of 16 bits: from the lowest, alpha, blue, green and red of 4 bits each (Unity's `RGBA4444`).
    Abgr4,
    /// A word of 16 bits: from the lowest, blue of 5 bits, green of 6 and red of 5 (Unity's `RGB565`).
    B5g6r5,
    /// A float of 16 bits for red.
    R16Float,
    /// Floats of 16 bits for red and green.
    Rg16Float,
    /// Floats of 16 bits for red, green, blue and alpha.
    Rgba16Float,
    /// A float of 32 bits for red.
    R32Float,
    /// Floats of 32 bits for red and green.
    Rg32Float,
    /// Floats of 32 bits for red, green, blue and alpha.
    Rgba32Float,
    /// A word of 32 bits: from the lowest, red, green and blue of 9 bits each, and an exponent of 5 that they share.
    Rgb9e5,
    /// BC1 (DXT1).
    Bc1,
    /// BC3 (DXT5).
    Bc3,
    /// BC4: red.
    Bc4,
    /// BC5: red and green.
    Bc5,
    /// BC6H: red, green and blue, each a float without a sign.
    Bc6h,
    /// BC7.
    Bc7,
}

impl PixelFormat {
    // By the engine's number.
    pub(crate) fn numbered(n: u32) -> Option<PixelFormat> {
        Some(match n {
            1 => Self::A8,
            2 => Self::Bgra4,
            3 => Self::Rgb8,
            4 => Self::Rgba8,
            5 => Self::Argb8,
            7 => Self::B5g6r5,
            9 => Self::R16,
            10 => Self::Bc1,
            12 => Self::Bc3,
            13 => Self::Abgr4,
            14 => Self::Bgra8,
            15 => Self::R16Float,
            16 => Self::Rg16Float,
            17 => Self::Rgba16Float,
            18 => Self::R32Float,
            19 => Self::Rg32Float,
            20 => Self::Rgba32Float,
            22 => Self::Rgb9e5,
            24 => Self::Bc6h,
            25 => Self::Bc7,
            26 => Self::Bc4,
            27 => Self::Bc5,
            62 => Self::Rg8,
            63 => Self::R8,
            72 => Self::Rg16,
            73 => Self::Rgb16,
            74 => Self::Rgba16,
            _ => return None,
        })
    }

    /// The width and height of a block in pixels: 4 by 4 for the formats of blocks (BC), and 1 by 1 for the others.
    pub fn block_pixels(self) -> (u32, u32) {
        match self {
            Self::Bc1 | Self::Bc3 | Self::Bc4 | Self::Bc5 | Self::Bc6h | Self::Bc7 => (4, 4),
            _ => (1, 1),
        }
    }

    /// The size in bytes of a block, or of a pixel in a format without blocks.
    pub fn block_size(self) -> usize {
        match self {
            Self::A8 | Self::R8 => 1,
            Self::R16 | Self::Rg8 | Self::Bgra4 | Self::Abgr4 | Self::B5g6r5 | Self::R16Float => 2,
            Self::Rgb8 => 3,
            Self::Rg16 | Self::Rgba8 | Self::Argb8 | Self::Bgra8 | Self::Rg16Float | Self::R32Float | Self::Rgb9e5 => 4,
            Self::Rgb16 => 6,
            Self::Rgba16 | Self::Rgba16Float | Self::Rg32Float | Self::Bc1 | Self::Bc4 => 8,
            Self::Rgba32Float | Self::Bc3 | Self::Bc5 | Self::Bc6h | Self::Bc7 => 16,
        }
    }

    // Or `None` if it is more than an address can state.
    pub(crate) fn size_of(self, (width, height): (u32, u32)) -> Option<usize> {
        let (wide, high) = self.block_pixels();
        (width.div_ceil(wide) as usize).checked_mul(height.div_ceil(high) as usize)?.checked_mul(self.block_size())
    }
}
