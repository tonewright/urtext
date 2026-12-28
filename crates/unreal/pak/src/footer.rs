// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use read_at::ReadAt;
use urtext_index::{codec_names, Codecs};
use urtext_cursor::{Cursor, Refused};
use urtext_fields::{Guid, Fields};

const MAGIC: u32 = 0x5a6f_12e1;
const NAME: usize = 32;
pub(crate) const SHA1: usize = 20;
const PLAIN: usize = 1 + 4 + 4 + 8 + 8 + SHA1;
const GUID: usize = 16;
const NAMED: usize = GUID + PLAIN + 5 * NAME;

struct Shape {
    len: usize,
    versions: &'static [u32],
}

// Every footer from Unreal 4.20 on, told apart by the place of the magic number, as later versions write more around
// it. Two releases write version 8: the earlier has room for four codec names and stores a codec in one byte.
const SHAPES: [Shape; 5] = [
    Shape { len: NAMED, versions: &[8, 10, 11, 12] },
    Shape { len: NAMED + 1, versions: &[9] },
    Shape { len: NAMED - NAME, versions: &[8] },
    Shape { len: GUID + PLAIN, versions: &[7] },
    Shape { len: PLAIN, versions: &[5, 6] },
];

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Method {
    Flags,
    Byte,
    Word,
}

impl Method {
    pub(crate) fn read(self, c: &mut Cursor) -> Result<u32, Refused> {
        match self {
            Method::Byte => c.u8().map(u32::from),
            Method::Word => c.u32(),
            // The places of Zlib, Gzip and a game's own in the list that `Footer::read` makes.
            Method::Flags => c.u32().map(|flags| match flags {
                0 => 0,
                _ if flags & 1 != 0 => 1,
                _ if flags & 2 != 0 => 2,
                _ => 3,
            }),
        }
    }

    pub(crate) fn short(self) -> u64 {
        if self == Method::Byte { 3 } else { 0 }
    }
}

pub(crate) struct Footer {
    pub(crate) guid: Guid,
    pub(crate) encrypted: bool,
    pub(crate) version: u32,
    pub(crate) index: (u64, u64),
    pub(crate) methods: Codecs,
    pub(crate) method: Method,
}

impl Footer {
    pub(crate) fn read(source: &dyn ReadAt, only: Option<u32>) -> Result<Footer, Refused> {
        let mut last = [0u8; NAMED + 1];
        let held = source.len().min(last.len() as u64) as usize;
        let last = &mut last[..held];
        source.read_at(source.len() - held as u64, last)?;
        let mut refused = if held < PLAIN { Refused::Short } else { Refused::Magic };
        for shape in SHAPES.iter().filter(|shape| shape.len <= held) {
            let mut c = Cursor::new(&last[held - shape.len..]);
            let guid = if shape.len > PLAIN { c.guid()? } else { Guid::default() };
            let encrypted = c.u8()? != 0;
            if c.u32()? != MAGIC {
                continue;
            }
            let version = c.u32()?;
            if !shape.versions.contains(&version) || only.is_some_and(|only| only != version) {
                refused = Refused::Version(version);
                continue;
            }
            let index = (c.u64()?, c.u64()?);
            c.skip(SHA1)?;
            if version == 9 && c.u8()? != 0 {
                return Err(Refused::unsupported("a pak with a frozen index"));
            }
            let method = match version {
                ..8 => Method::Flags,
                8 if shape.len < NAMED => Method::Byte,
                _ => Method::Word,
            };
            let methods = match method {
                Method::Flags => Codecs::new(["Zlib", "Gzip", "a game's own"]),
                _ => Codecs::new(codec_names(c.take(c.left())?, NAME).filter(|name| !name.is_empty())),
            };
            return Ok(Footer { guid, encrypted, version, index, methods, method });
        }
        Err(refused)
    }
}
