// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt;
use crate::bulk::{bulk, Place};
use crate::{property, Header, Object};
use bc7prep::Header as Rearranged;
use urtext_cursor::{Cursor, Refused};

const PROVIDER: &[&str] = &["OodleTextureStorageProviderFactory"];
const OPT_DATA: u32 = 1 << 30;
const CPU_COPY: u32 = 1 << 29;
// The version Unreal 5.2 and 5.3 share: the later, and every one after, says whether a texture's levels are its own.
const FLAGGED: i32 = 1009;
const DERIVED: usize = 16;
const MOST_LEVELS: usize = 32;

/// One level of a texture: its size and where its bytes lie.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Level {
    /// Its width in texels.
    pub width: u32,
    /// Its height in texels.
    pub height: u32,
    /// Where its bytes lie.
    pub place: Place,
    // What its bytes are rearranged under, where they are.
    pub(crate) prep: Option<Rearranged>,
}

/// A cooked `UTexture2D`: its pixel format and its levels, largest first.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Texture {
    /// Its pixel format, as the engine names it (`PF_BC7`).
    pub format: String,
    /// Whether the game samples it as sRGB, as its `SRGB` setting says; the engine's default where it states none.
    pub srgb: bool,
    /// Its levels, largest first.
    pub levels: Vec<Level>,
}

/// What puts a rearranged level back, keeping its buffer from one level to the next.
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
    /// The classes it is read from.
    pub const CLASSES: &[&str] = &["Texture2D"];

    /// The texture `object` is, its levels where its own platform data places them or, where it keeps none, where the Oodle
    /// storage provider in it does; none where it is no `Texture2D`. Where neither does, Unreal 4's has no levels, and
    /// Unreal 5's is refused.
    pub fn read(object: Object) -> Result<Option<Texture>, Refused> {
        if !object.is_a(Texture::CLASSES) {
            return Ok(None);
        }
        let (package, export, uexp) = (object.header(), object.export(), object.package().bytes());
        let five = package.versions.five();
        let located = package.located(export, uexp)?;
        let (data, at) = (located.data, located.at);
        let mut c = Cursor::new(data);
        let mut srgb = true;
        property::tagged(&mut c, package, export, |tag| {
            if tag.is(package, "SRGB") {
                srgb = tag.boolean()?;
            }
            Ok(())
        })?;
        c.skip(2 + 2)?;
        if !c.bool()? {
            return Err(Refused::unsupported("a texture not cooked"));
        }
        // The flag is written only where what follows is not a format's name and offset.
        let flagged = (package.departures().levels_flagged || package.versions.since(FLAGGED)?) && !formatted(c.clone());
        let with_data = !flagged || c.bool()?;
        let mut texture = None;
        each_format(&mut c, package, located.cooked, |c| {
            // Whether the levels lie in the editor's own store, and room for its key.
            if five && c.take(DERIVED)?[0] != 0 {
                return Err(Refused::unsupported("a texture whose levels are not cooked"));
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
                return Err(Refused::Virtual);
            }
            texture = Some(Texture { format, srgb, levels });
            Ok(())
        })?;
        let Some(mut texture) = texture else { return Ok(None) };
        if !with_data {
            texture.levels = match provided(object)? {
                Some(levels) => levels,
                None if !five => Vec::new(),
                None => return Err(Refused::unsupported("a texture whose levels another object keeps")),
            };
        }
        Ok(Some(texture))
    }

    /// The DXGI format its levels are in, the sRGB one where it is sampled so and there is one; none for a format this reader
    /// does not map.
    pub fn dxgi(&self) -> Option<u32> {
        let format = dxgi(&self.format)?;
        Some(match format {
            28 | 71 | 74 | 77 | 98 if self.srgb => format + 1,
            87 if self.srgb => 91,
            _ => format,
        })
    }
}

impl Level {
    /// Its pixels as the GPU reads them, out of the bytes at its [`place`](Level::place): put back where Oodle Texture
    /// rearranged them.
    pub fn pixels<'r>(&self, bytes: &'r [u8], unprep: &'r mut Unprep) -> Result<&'r [u8], Refused> {
        match &self.prep {
            Some(header) if header.rearranged() => {
                unprep.decoder.decode(header, bytes, &mut unprep.out).map_err(|_| Refused::Layout("a rearranged level"))?;
                Ok(&unprep.out)
            }
            _ => Ok(bytes),
        }
    }
}

/// The DXGI format the levels of a pixel format (`PF_BC7`) are in, never an sRGB one: [`Texture::dxgi`] knows which it is;
/// none for one this reader does not map.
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

// Whether a pixel format's name and how long what it states is come next: a flag before them would make that length one past
// four bytes.
fn formatted(mut c: Cursor) -> bool {
    c.skip(8).is_ok() && matches!(c.i64(), Ok(1..=0xffff_ffff))
}

fn counted(c: &mut Cursor) -> Result<usize, Refused> {
    let n = c.count()?;
    if n > MOST_LEVELS {
        return Err(Refused::Layout("a level count"));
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
        let next = match package.departures().offsets_from_here || package.versions.five() {
            true => here.checked_add_signed(skip),
            false => u64::try_from(skip).ok().and_then(|skip| skip.checked_sub(cooked)),
        };
        let next = next.filter(|&next| next > here).ok_or(Refused::Layout("a format's end"))?;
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
        // Which texture it is for, nothing says.
        let stray = |object: Object| object.is_a(PROVIDER) && !object.outer().is_some_and(|outer| outer.is_a(Texture::CLASSES));
        return match *texture.package().strays.get_or_init(|| texture.package().objects().any(stray)) {
            true => Err(Refused::unsupported("a texture whose levels another object keeps")),
            false => Ok(None),
        };
    };
    let (package, provider) = (texture.header(), provider.export());
    let located = package.located(provider, texture.package().bytes())?;
    let (at, mut c) = (located.at, Cursor::new(located.data));
    property::object(&mut c, package, provider)?;
    let mut levels = None;
    each_format(&mut c, package, located.cooked, |c| {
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
