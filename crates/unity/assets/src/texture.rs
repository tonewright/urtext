// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use urtext_cursor::Refused;
use urtext_trees::{Struct, Value};

use crate::fields::Needs;
use crate::{Data, PixelFormat};

/// A texture of one image (`Texture2D`).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Texture<'v> {
    /// Its name.
    pub name: &'v str,
    /// How the pixels of its levels are stored, once [`Pixels::level`] has unpacked them.
    pub format: PixelFormat,
    /// The width of its first level in pixels.
    pub width: u32,
    /// The height of its first level in pixels.
    pub height: u32,
    /// The number of its levels (mips), or 0 if the game fills the texture while it runs. [`Texture::level_size`] gives the size
    /// of each.
    pub level_count: u32,
    /// Whether its colours are sRGB, and not linear.
    pub srgb: bool,
    /// Where its pixels lie. [`Texture::pixels`] reads them.
    pub data: Data<'v>,
    packing: Packing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Packing {
    Plain,
    // By Crunch, which packs all levels together. The number is how many of the first are left out.
    Crunch(u32),
}

/// The pixels of a [`Texture`].
#[derive(Debug)]
pub struct Pixels<'b> {
    format: PixelFormat,
    sizes: Vec<(u32, u32)>,
    held: Held<'b>,
}

#[derive(Debug)]
enum Held<'b> {
    // The levels one after another, the first at the start.
    Plain(&'b [u8]),
    // The number of levels before the first.
    Crunched(Box<crunch::Texture<'b>>, usize),
}

/// One level of a texture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Level<'b> {
    /// Its width in pixels.
    pub width: u32,
    /// Its height in pixels.
    pub height: u32,
    /// Its pixels or blocks, from the left of its lowest row on, without padding.
    pub bytes: &'b [u8],
}

impl<'v> Texture<'v> {
    /// The numbers of the classes that [`Texture::read`] reads.
    pub const CLASSES: &'static [i32] = &[28];

    /// Reads `object` as a texture. Returns `None` if it is of another class. Fails with [`Refused::Unsupported`] if its pixels
    /// are in a format that [`PixelFormat`] lacks, such as those of phones, or are laid out for a console.
    pub fn read(object: &Struct<'v>) -> Result<Option<Texture<'v>>, Refused> {
        if object.type_name() != "Texture2D" {
            return Ok(None);
        }
        let (width, height) = (object.number("m_Width")?, object.number("m_Height")?);
        let (images, levels) = (object.number("m_ImageCount")?, object.number("m_MipCount")?);
        if images > 1 {
            return Err(Refused::unsupported("a texture of more than one image"));
        }
        let level_count = if images == 0 { 0 } else { levels };
        if level_count > 0 && (width == 0 || height == 0) || level_count > width.max(height).checked_ilog2().map_or(0, |halves| halves + 1) {
            return Err(Refused::Malformed("m_MipCount"));
        }
        // Since Unity 2020, how a console lays out the pixels, which is empty for others.
        let plain = match object.get("m_PlatformBlob") {
            None => true,
            Some(Value::Array(layout)) => layout.is_empty(),
            Some(Value::Bytes(layout)) => layout.is_empty(),
            Some(_) => return Err(Refused::Malformed("m_PlatformBlob")),
        };
        if !plain {
            return Err(Refused::unsupported("a texture laid out for a console"));
        }
        let number = object.number("m_TextureFormat")?;
        let (format, packing) = match number {
            28 => (Some(PixelFormat::Bc1), Packing::Crunch(0)),
            29 => (Some(PixelFormat::Bc3), Packing::Crunch(0)),
            _ => (PixelFormat::numbered(number), Packing::Plain),
        };
        Ok(Some(Texture {
            name: object.text("m_Name")?,
            format: format.ok_or_else(|| Refused::Unsupported(format!("a texture of format {number}").into()))?,
            width,
            height,
            level_count,
            srgb: match object.number("m_ColorSpace")? {
                0 => false,
                1 => true,
                _ => return Err(Refused::Malformed("m_ColorSpace")),
            },
            data: Data::of(object, object.bytes("image data")?)?,
            packing,
        }))
    }

    /// Whether Crunch packed its pixels. Then [`Pixels::level`] unpacks each level, and any level needs all of [`Texture::data`].
    pub fn is_packed(&self) -> bool {
        self.packing != Packing::Plain
    }

    /// The width and height of level `n` in pixels, from the largest at 0, or `None` past the last. Each level is half as wide
    /// and high as the one before, but at least one pixel.
    pub fn level_size(&self, n: u32) -> Option<(u32, u32)> {
        (n < self.level_count).then(|| [self.width, self.height].map(|pixels| pixels.checked_shr(n).unwrap_or(0).max(1)).into())
    }

    /// Returns the texture without its `n` largest levels, and without their bytes in [`Texture::data`] unless it
    /// [is packed](Texture::is_packed). A program that needs only small levels then reads no others.
    pub fn without_largest(mut self, n: u32) -> Result<Texture<'v>, Refused> {
        let n = n.min(self.level_count);
        match &mut self.packing {
            Packing::Crunch(left_out) => *left_out += n,
            Packing::Plain => self.data = self.size_of_first(n).and_then(|size| self.data.after(size)).ok_or(Refused::Malformed("image data"))?,
        }
        // Without any level it keeps the size of its last.
        (self.width, self.height) = self.level_size(n).or_else(|| self.level_size(n.checked_sub(1)?)).unwrap_or((self.width, self.height));
        self.level_count -= n;
        Ok(self)
    }

    /// Returns the pixels from the bytes that lie at [`Texture::data`]. Fails with [`Refused::Malformed`] if they are too few.
    pub fn pixels<'b>(&self, bytes: &'b [u8]) -> Result<Pixels<'b>, Refused> {
        let held = match self.packing {
            Packing::Crunch(left_out) if self.level_count > 0 => {
                let packed = crunch::Texture::open(bytes).map_err(refused)?;
                let blocks = if self.format == PixelFormat::Bc1 { crunch::Blocks::Bc1 } else { crunch::Blocks::Bc3 };
                let size = [packed.width(), packed.height()].map(|pixels| (pixels >> left_out).max(1));
                if (packed.blocks(), size, packed.levels()) != (blocks, [self.width, self.height], (left_out + self.level_count) as usize) {
                    return Err(Refused::Malformed("the head of a texture packed by Crunch"));
                }
                Held::Crunched(Box::new(packed), left_out as usize)
            }
            _ => Held::Plain(self.size_of_first(self.level_count).and_then(|size| bytes.get(..size)).ok_or(Refused::Malformed("image data"))?),
        };
        Ok(Pixels { format: self.format, sizes: (0..self.level_count).map_while(|n| self.level_size(n)).collect(), held })
    }

    // The size in bytes of the first `n` levels.
    fn size_of_first(&self, n: u32) -> Option<usize> {
        (0..n).try_fold(0_usize, |size, n| size.checked_add(self.format.size_of(self.level_size(n)?)?))
    }
}

impl<'b> Pixels<'b> {
    /// How the pixels of each level are stored.
    pub fn format(&self) -> PixelFormat {
        self.format
    }

    /// The number of levels.
    pub fn level_count(&self) -> u32 {
        self.sizes.len() as u32
    }

    /// Returns level `n`, from the largest at 0, or `None` past the last. If the pixels are packed, it unpacks the level into
    /// `out`, which it can reuse for the next, and otherwise leaves `out` as it is. Fails with [`Refused::Malformed`] if the
    /// pixels are damaged.
    pub fn level<'o>(&self, n: u32, out: &'o mut Vec<u8>) -> Result<Option<Level<'o>>, Refused>
    where
        'b: 'o,
    {
        let n = n as usize;
        let Some(&(width, height)) = self.sizes.get(n) else { return Ok(None) };
        let size = |&size: &(u32, u32)| self.format.size_of(size).expect("fitted in all levels");
        let bytes = match &self.held {
            Held::Plain(bytes) => &bytes[self.sizes[..n].iter().map(size).sum()..][..size(&(width, height))],
            Held::Crunched(packed, left_out) => {
                packed.level(left_out + n, out).expect("has as many levels").map_err(refused)?;
                out
            }
        };
        Ok(Some(Level { width, height, bytes }))
    }
}

fn refused(why: crunch::Refused) -> Refused {
    match why {
        crunch::Refused::Corrupt(_) | crunch::Refused::Mark => Refused::Malformed("a texture packed by Crunch"),
        why => Refused::Unsupported(why.to_string().into()),
    }
}
