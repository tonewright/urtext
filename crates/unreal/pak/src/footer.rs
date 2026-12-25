// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use read_at::ReadAt;
use urtext_blocks::Codec;
use urtext_cursor::{Cursor, Guid, Refused};

const MAGIC: u32 = 0x5a6f_12e1;
const NAME: usize = 32;
const PLAIN: usize = 1 + 4 + 4 + 8 + 8 + 20;
const GUID: usize = 16;
const NAMED: usize = GUID + PLAIN + 5 * NAME;

struct Shape {
    len: usize,
    versions: &'static [u32],
}

// Every footer from Unreal 4.20 on, told apart by where its magic lies: a later version writes more around it. Two
// engines state version 8, and the earlier has room for four codecs' names and writes a codec in one byte.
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

pub(crate) struct Named {
    pub(crate) name: String,
    pub(crate) codec: Option<Codec>,
}

impl Named {
    fn new(name: &str) -> Named {
        Named { name: name.to_string(), codec: Codec::named(name) }
    }
}

pub(crate) struct Footer {
    pub(crate) guid: Guid,
    pub(crate) encrypted: bool,
    pub(crate) version: u32,
    pub(crate) index: (u64, u64),
    pub(crate) methods: Vec<Named>,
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
            let guid = if shape.len > PLAIN { Guid(c.guid()?) } else { Guid::default() };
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
            c.skip(20)?;
            if version == 9 && c.u8()? != 0 {
                return Err(Refused::Layout("a frozen index"));
            }
            let method = match version {
                ..8 => Method::Flags,
                8 if shape.len < NAMED => Method::Byte,
                _ => Method::Word,
            };
            let methods = methods(&mut c, method)?;
            return Ok(Footer { guid, encrypted, version, index, methods, method });
        }
        Err(refused)
    }
}

fn methods(c: &mut Cursor, method: Method) -> Result<Vec<Named>, Refused> {
    if method == Method::Flags {
        return Ok(["", "Zlib", "Gzip", "a game's own"].map(Named::new).into());
    }
    let mut methods = vec![Named::new("")];
    while c.left() >= NAME {
        let name = c.take(NAME)?;
        let end = name.iter().position(|&b| b == 0).unwrap_or(name.len());
        if end > 0 {
            methods.push(Named::new(&String::from_utf8_lossy(&name[..end])));
        }
    }
    Ok(methods)
}
