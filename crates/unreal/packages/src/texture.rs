// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt;
use crate::bulk::{bulk, Place};
use crate::object::Located;
use crate::{property, Header, Object};
use bc7prep::Header as Rearranged;
use urtext_cursor::{Cursor, Refused};
use urtext_fields::Fields;

const PROVIDER: &[&str] = &["OodleTextureStorageProviderFactory"];
const OPT_DATA: u32 = 1 << 30;
const CPU_COPY: u32 = 1 << 29;
// Unreal 5.2 and 5.3 share this version. From 5.3 on a texture says whether its own data holds its levels.
const FLAGGED: i32 = 1009;
const DERIVED: usize = 16;
const MOST_LEVELS: usize = 32;

/// One level (mip) of a texture: its size and where its bytes lie.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Level {
    /// The width in texels.
    pub width: u32,
    /// The height in texels.
    pub height: u32,
    /// Where the level's bytes lie. [`Level::pixels`] turns them into pixels.
    pub place: Place,
    // How Oodle Texture rearranged the bytes, if it did.
    pub(crate) prep: Option<Rearranged>,
}

/// A cooked `UTexture2D`: its pixel format and its levels.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Texture {
    /// The pixel format, as the engine names it (`PF_BC7`).
    pub format: String,
    /// Whether the game samples it as sRGB: its `SRGB` property or, if not stated, the engine's default of `true`.
    pub srgb: bool,
    /// The levels, largest first.
    pub levels: Vec<Level>,
}

/// Restores levels whose bytes Oodle Texture rearranged. Using one for many levels reuses its buffers.
#[derive(Default)]
pub struct Unprep {
    decoder: bc7prep::Decoder,
    out: Vec<u8>,
}

impl fmt::Debug for Unprep {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Unprep").finish_non_exhaustive()
    }
}

impl Texture {
    /// The classes that [`Texture::read`] reads.
    pub const CLASSES: &[&str] = &["Texture2D"];

    /// Reads `object` as a texture. Returns `None` if it is of another class, or has no pixel format.
    ///
    /// The levels lie where the texture's own data says or, if that holds none, where the Oodle storage provider inside
    /// the texture does. Without either, a texture of Unreal 4 has no levels. One of Unreal 5 fails with
    /// [`Refused::Unsupported`], as does one whose package has a provider outside every texture. A virtual texture
    /// fails so too.
    pub fn read(object: Object) -> Result<Option<Texture>, Refused> {
        if !object.is_a(Texture::CLASSES) {
            return Ok(None);
        }
        let (package, export) = (object.header(), object.export());
        let five = package.versions.five();
        let Located { data, at, cooked } = object.located()?;
        let mut c = Cursor::new(data);
        let mut srgb = true;
        property::tagged(&mut c, package, export, |tag| {
            if tag.is(package, "SRGB") {
                srgb = tag.boolean()?;
            }
            Ok(())
        })?;
        c.skip(2 * crate::stripped::SIZE)?;
        if !c.bool()? {
            return Err(Refused::unsupported("an uncooked texture"));
        }
        // The flag is written only if a pixel format's name and offset do not come next.
        let flagged = (package.departures.levels_flagged || package.versions.since(FLAGGED)?) && !formatted(c.clone());
        let with_data = !flagged || c.bool()?;
        let mut texture = None;
        each_format(&mut c, package, cooked, |c| {
            // Whether the levels lie in the editor's own store, then room for their key.
            if five && c.take(DERIVED)?[0] != 0 {
                return Err(Refused::unsupported("a texture with uncooked levels"));
            }
            let (_, _, packed) = (c.i32()?, c.i32()?, c.u32()?);
            let format = c.fstring()?.into_owned();
            if packed & OPT_DATA != 0 {
                c.skip(8)?;
            }
            if packed & CPU_COPY != 0 {
                c.skip(3 * 4 + 1 + 1)?;
                let copy = usize::try_from(c.u64()?).map_err(|_| Refused::Short)?;
                c.skip(copy)?;
            }
            c.skip(4)?;
            let mut levels = Vec::new();
            for _ in 0..counted(c)? {
                if !five {
                    c.bool()?;
                }
                let place = if with_data { bulk(c, package, at)? } else { Place::Absent };
                let (width, height) = (c.u32()?, c.u32()?);
                c.skip(4)?;
                levels.push(Level { width, height, place, prep: None });
            }
            if c.bool()? {
                return Err(Refused::unsupported("a virtual texture"));
            }
            texture = Some(Texture { format, srgb, levels });
            Ok(())
        })?;
        let Some(mut texture) = texture else { return Ok(None) };
        if !with_data {
            texture.levels = match provided(object)? {
                Some(levels) => levels,
                None if !five => Vec::new(),
                None => return Err(Refused::unsupported("a texture whose levels belong to another object")),
            };
        }
        Ok(Some(texture))
    }

    /// Returns the number of the levels' `DXGI_FORMAT`, the sRGB one if [`Texture::srgb`] is set and the format has
    /// one. Returns `None` for a pixel format that this reader does not map.
    pub fn dxgi(&self) -> Option<u32> {
        // The sRGB form of a format is the next number, except for BGRA8.
        let format = dxgi(&self.format)?;
        Some(match format {
            28 | 71 | 74 | 77 | 98 if self.srgb => format + 1,
            87 if self.srgb => 91,
            _ => format,
        })
    }
}

impl Level {
    /// Returns the level's pixels as the GPU reads them, given the bytes at [`Level::place`]. Bytes that Oodle Texture
    /// rearranged are restored in the buffer of `unprep`, and others are returned as they are.
    pub fn pixels<'r>(&self, bytes: &'r [u8], unprep: &'r mut Unprep) -> Result<&'r [u8], Refused> {
        match &self.prep {
            Some(header) if header.rearranged() => {
                unprep.decoder.decode(header, bytes, &mut unprep.out).map_err(|_| Refused::Malformed("a texture level packed by BC7Prep"))?;
                Ok(&unprep.out)
            }
            _ => Ok(bytes),
        }
    }
}

/// Returns the number of the `DXGI_FORMAT` for a pixel format as the engine names it (`PF_BC7`). It is never an sRGB
/// one, which [`Texture::dxgi`] chooses. Returns `None` for a pixel format that this reader does not map.
pub fn dxgi(format: &str) -> Option<u32> {
    Some(match format {
        "PF_DXT1" => 71,
        "PF_DXT3" => 74,
        "PF_DXT5" => 77,
        "PF_BC4" => 80,
        "PF_BC5" => 83,
        "PF_BC6H" => 95,
        "PF_BC7" => 98,
        "PF_B8G8R8A8" => 87,
        "PF_R8G8B8A8" => 28,
        "PF_G8" => 61,
        "PF_FloatRGBA" => 10,
        "PF_G16" => 56,
        "PF_R16F" => 54,
        _ => return None,
    })
}

// Whether a pixel format's name and the offset past its data come next. If a flag came before them, the offset would
// read as more than four bytes can hold.
fn formatted(mut c: Cursor) -> bool {
    c.skip(8).is_ok() && matches!(c.i64(), Ok(1..=0xffff_ffff))
}

fn counted(c: &mut Cursor) -> Result<usize, Refused> {
    let n = c.count()?;
    if n > MOST_LEVELS {
        return Err(Refused::Malformed("a level count"));
    }
    Ok(n)
}

fn each_format(c: &mut Cursor, package: &Header, cooked: u64, mut first: impl FnMut(&mut Cursor) -> Result<(), Refused>) -> Result<(), Refused> {
    let mut read = false;
    loop {
        let name = package.name(c)?;
        if package.is(name, "None") {
            return Ok(());
        }
        let here = c.at() as u64;
        let skip = c.i64()?;
        let next = match package.departures.offsets_from_here || package.versions.five() {
            true => here.checked_add_signed(skip),
            false => u64::try_from(skip).ok().and_then(|skip| skip.checked_sub(cooked)),
        };
        let next = next.filter(|&next| next > here).ok_or(Refused::Malformed("a format's end"))?;
        let next = usize::try_from(next).map_err(|_| Refused::Short)?;
        if !read {
            first(c)?;
            read = true;
        }
        c.seek(next)?;
    }
}

fn provided(texture: Object) -> Result<Option<Vec<Level>>, Refused> {
    let Some(provider) = texture.inner().find(|object| object.is_a(PROVIDER)) else {
        // Nothing says which texture such a provider is for.
        let stray = |object: Object| object.is_a(PROVIDER) && !object.outer().is_some_and(|outer| outer.is_a(Texture::CLASSES));
        return match *texture.package().strays.get_or_init(|| texture.package().objects().any(stray)) {
            true => Err(Refused::unsupported("a texture whose levels belong to another object")),
            false => Ok(None),
        };
    };
    let package = texture.header();
    let Located { data, at, cooked } = provider.located()?;
    let mut c = Cursor::new(data);
    property::object(&mut c, package, provider.export())?;
    let mut levels = None;
    each_format(&mut c, package, cooked, |c| {
        let mut read = Vec::new();
        for _ in 0..counted(c)? {
            let (width, height) = (c.u32()?, c.u32()?);
            c.skip(4)?;
            let prep = match c.bool()? {
                true => {
                    c.skip(4)?;
                    let flags = c.u32()?;
                    let mut modes = [0u32; bc7prep::MODES];
                    for mode in &mut modes {
                        *mode = c.u32()?;
                    }
                    Some(Rearranged { modes, flags })
                }
                false => None,
            };
            read.push(Level { width, height, place: bulk(c, package, at)?, prep });
        }
        levels = Some(read);
        Ok(())
    })?;
    Ok(levels)
}
