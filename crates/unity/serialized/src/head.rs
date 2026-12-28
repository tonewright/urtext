// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use urtext_cursor::{Cursor, Ranges, Refused};

// The first format with 64-bit sizes.
pub(crate) const LARGE: u32 = 22;
const OLDEST: u32 = 17;
const NEWEST: u32 = 22;
// No engine has written a format near this, so what states a later one is no serialized file.
const PLAUSIBLE: u32 = 100;
const SMALL_HEAD: usize = 20;
const LARGE_HEAD: usize = 48;

pub(crate) struct Head {
    pub(crate) format: u32,
    // Where the objects start.
    pub(crate) data: u64,
    pub(crate) len: u64,
    pub(crate) metadata: Vec<u8>,
}

impl Head {
    pub(crate) fn read(source: &mut dyn Ranges) -> Result<Head, Refused> {
        if source.len() < SMALL_HEAD as u64 {
            return Err(Refused::Magic);
        }
        let mut bytes = Vec::new();
        source.range(0, source.len().min(LARGE_HEAD as u64) as usize, &mut bytes)?;
        let mut c = Cursor::new(&bytes);
        let (mut metadata, mut len, format, mut data) = (c.be_u32()?, u64::from(c.be_u32()?), c.be_u32()?, u64::from(c.be_u32()?));
        if !(OLDEST..=NEWEST).contains(&format) {
            // A serialized file has no mark. In a file of another kind, such as a bundle, these numbers are not sizes.
            let fits = u64::from(metadata) <= source.len() && len <= source.len();
            return Err(if fits && (1..=PLAUSIBLE).contains(&format) { Refused::Version(format) } else { Refused::Magic });
        }
        match c.u8()? {
            0 => {}
            1 => return Err(Refused::unsupported("a serialized file with big-endian numbers")),
            _ => return Err(Refused::Magic),
        }
        // The rest of the word is reserved.
        c.skip(3)?;
        let mut head = SMALL_HEAD;
        if format >= LARGE {
            (metadata, len, data) = (c.be_u32()?, c.be_u64()?, c.be_u64()?);
            head = LARGE_HEAD;
        }
        if len > source.len() || data > len {
            return Err(Refused::Short);
        }
        source.range(head as u64, metadata as usize, &mut bytes)?;
        Ok(Head { format, data, len, metadata: bytes })
    }
}
