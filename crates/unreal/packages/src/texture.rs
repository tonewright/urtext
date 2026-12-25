// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::bulk::{bulk, Place};
use crate::{property, Export, Package, Payloads};
use bc7prep::Header;
use crate::package::FIVE;
use urtext_cursor::{Cursor, Refused};

const NUMBER: Refused = Refused::Layout("a level's number");
const OPT_DATA: u32 = 1 << 30;
const CPU_COPY: u32 = 1 << 29;
// Unreal 5.2 and 5.3, of which the later alone says whether a texture's levels are its own, and those after.
const FLAGGED: std::ops::RangeInclusive<i32> = 1009..=1011;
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
    pub(crate) prep: Option<Header>,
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

impl Texture {
    /// The texture `package` exports, its levels where its own platform data places them or, where it keeps none,
    /// where the Oodle storage provider beside it does; none where it exports no `Texture2D`. Where neither does, Unreal 4's
    /// has no levels, and Unreal 5's is refused.
    pub fn read(package: &Package, uexp: &[u8]) -> Result<Option<Texture>, Refused> {
        let Some((n, export)) = package.exports().iter().enumerate().find(|(_, e)| !e.is_default() && package.class(e) == Some("Texture2D")) else {
            return Ok(None);
        };
        let engine = package.released()?;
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
            return Err(Refused::Layout("a texture not cooked"));
        }
        let with_data = match package.departures().levels_flagged || FLAGGED.contains(&engine) {
            // The flag is written only where what follows is not a format's name and offset.
            true => formatted(c.clone()) || c.bool()?,
            false => engine < *FLAGGED.start() || c.bool()?,
        };
        let mut texture = None;
        each_format(&mut c, package, located.cooked, |c| {
            // Whether the levels lie in the editor's own store, and room for its key.
            if engine >= FIVE && c.take(DERIVED)?[0] != 0 {
                return Err(Refused::Layout("a texture whose levels are not cooked"));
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
                if engine < FIVE {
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
            texture.levels = match provided(package, uexp, n)? {
                Some(levels) => levels,
                None if engine < FIVE => Vec::new(),
                None => return Err(Refused::Layout("a texture whose levels another object keeps")),
            };
        }
        Ok(Some(texture))
    }

    /// Level `n`'s bytes as the GPU reads them, read from `payloads` and put back where Oodle Texture rearranged
    /// them; none where the cook kept none or the file it lies in is not there.
    pub fn level<'p: 'r, 'r>(&self, n: usize, payloads: &Payloads<'p>, unprep: &'r mut Unprep) -> Result<Option<&'r [u8]>, Refused> {
        let place = self.levels.get(n).ok_or(NUMBER)?.place;
        payloads.at(place)?.map(|bytes| self.level_in(n, bytes, unprep)).transpose()
    }

    /// [`Texture::level`] out of the bytes at its [`Level::place`] alone.
    pub fn level_in<'r>(&self, n: usize, bytes: &'r [u8], unprep: &'r mut Unprep) -> Result<&'r [u8], Refused> {
        match &self.levels.get(n).ok_or(NUMBER)?.prep {
            Some(header) if header.rearranged() => {
                unprep.decoder.decode(header, bytes, &mut unprep.out).map_err(|_| Refused::Layout("a rearranged level"))?;
                Ok(&unprep.out)
            }
            _ => Ok(bytes),
        }
    }
}

/// The DXGI format a pixel format's levels are laid out in, as a game creates its textures; none for one this
/// reader does not map.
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

fn each_format(c: &mut Cursor, package: &Package, cooked: u64, mut first: impl FnMut(&mut Cursor) -> Result<(), Refused>) -> Result<(), Refused> {
    let mut read = false;
    loop {
        let name = package.name(c)?;
        if package.is(name, "None") {
            return Ok(());
        }
        let here = c.at() as u64;
        let skip = c.i64()?;
        let next = match package.departures().offsets_from_here || package.engine >= FIVE {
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

fn provided(package: &Package, uexp: &[u8], texture: usize) -> Result<Option<Vec<Level>>, Refused> {
    let providers: Vec<&Export> = package.exports().iter().filter(|e| !e.is_default() && package.class(e) == Some("OodleTextureStorageProviderFactory")).collect();
    let provider = match providers.iter().find(|e| package.outer(e) == Some(texture)) {
        Some(provider) => *provider,
        None if providers.len() == 1 => providers[0],
        None => return Ok(None),
    };
    let located = package.located(provider, uexp)?;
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
                    Some(Header { modes, flags })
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
