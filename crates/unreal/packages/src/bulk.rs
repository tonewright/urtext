// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt;
use crate::Header;
use urtext_cursor::{Cursor, Refused};

const AT_END: u32 = 0x1;
const ZLIB: u32 = 0x2;
const UNUSED: u32 = 0x20;
const SEPARATE: u32 = 0x100;
const OPTIONAL: u32 = 0x800;
const WIDE: u32 = 0x2000;
const DUPLICATE: u32 = 0x4000;
const BAD_VERSION: u32 = 0x8000;
const NO_FIX_UP: u32 = 0x1_0000;

/// Where the bytes of a payload (the engine's bulk data) lie. Each file's variant holds an offset and a size in bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Place {
    /// Nowhere: the cook kept no bytes for the payload.
    Absent,
    /// In the package's `.uexp`, or in the package itself if it comes from a container.
    Uexp(u64, u64),
    /// In the package's `.ubulk`.
    Ubulk(u64, u64),
    /// In the package's `.uptnl`, which holds the optional payloads that lower-end platforms leave out.
    Uptnl(u64, u64),
}

/// The complete files that a package's payloads lie in.
#[derive(Clone, Copy, Default)]
pub struct Payloads<'a> {
    /// The package's `.uexp`, or the whole package if it comes from a container.
    pub uexp: &'a [u8],
    /// The package's `.ubulk`, if it has one.
    pub ubulk: Option<&'a [u8]>,
    /// The package's `.uptnl`, if it has one.
    pub uptnl: Option<&'a [u8]>,
}

impl fmt::Debug for Payloads<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Payloads").field("uexp", &self.uexp.len()).field("ubulk", &self.ubulk.map(<[u8]>::len)).field("uptnl", &self.uptnl.map(<[u8]>::len)).finish_non_exhaustive()
    }
}

impl<'a> Payloads<'a> {
    /// Returns the bytes at `place`, or `None` if it is [`Place::Absent`] or its file was not given. Fails with
    /// [`Refused::Short`] if the file ends before they do.
    pub fn at(&self, place: Place) -> Result<Option<&'a [u8]>, Refused> {
        let (file, offset, len) = match place {
            Place::Absent => return Ok(None),
            Place::Uexp(offset, len) => (Some(self.uexp), offset, len),
            Place::Ubulk(offset, len) => (self.ubulk, offset, len),
            Place::Uptnl(offset, len) => (self.uptnl, offset, len),
        };
        let Some(file) = file else { return Ok(None) };
        let [from, end] = [Some(offset), offset.checked_add(len)].map(|at| at.and_then(|at| usize::try_from(at).ok()).ok_or(Refused::Short));
        file.get(from?..end?).map(Some).ok_or(Refused::Short)
    }
}

pub(crate) fn bulk(c: &mut Cursor, package: &Header, at: u64) -> Result<Place, Refused> {
    let (flags, len, offset) = match package.resources.is_empty() {
        true => stated(c, package)?,
        false => match c.i32()? {
            -1 => return Ok(Place::Absent),
            n => match usize::try_from(n).ok().and_then(|n| package.resources.get(n)) {
                Some(held) if held.file == 0 => (held.flags, held.len, held.offset),
                Some(_) => return Err(Refused::unsupported("a payload in a numbered bulk data file")),
                None => return Err(Refused::Malformed("a payload's number")),
            },
        },
    };
    if flags & ZLIB != 0 {
        return Err(Refused::Compression("zlib payload".into()));
    }
    Ok(match flags {
        _ if flags & UNUSED != 0 || len == 0 => Place::Absent,
        _ if flags & OPTIONAL != 0 => Place::Uptnl(offset, len),
        _ if flags & SEPARATE != 0 => Place::Ubulk(offset, len),
        _ if flags & AT_END != 0 => Place::Uexp(package.in_uexp(offset).ok_or(Refused::Malformed("a payload's place"))?, len),
        _ => {
            let inline = at + c.at() as u64;
            c.skip(usize::try_from(len).map_err(|_| Refused::Short)?)?;
            Place::Uexp(inline, len)
        }
    })
}

fn stated(c: &mut Cursor, package: &Header) -> Result<(u32, u64, u64), Refused> {
    let flags = c.u32()?;
    let wide = flags & WIDE != 0;
    let mut sized = || if wide { c.u64() } else { c.u32().map(u64::from) };
    sized()?;
    let len = sized()?;
    let mut offset = c.i64()?;
    if flags & NO_FIX_UP == 0 {
        offset = offset.checked_add(package.bulk_start).ok_or(Refused::Malformed("a payload's place"))?;
    }
    if flags & BAD_VERSION != 0 {
        c.skip(2)?;
    }
    if flags & DUPLICATE != 0 {
        c.skip(4 + if wide { 8 } else { 4 } + 8)?;
    }
    Ok((flags, len, u64::try_from(offset).map_err(|_| Refused::Malformed("a payload's place"))?))
}
