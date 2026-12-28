// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use read_at::ReadAt;
use urtext_cursor::{Cursor, Ranges, Refused};

const MARK: &[u8] = b"UnityFS";
const OLDER: [&[u8]; 3] = [b"UnityWeb", b"UnityRaw", b"UnityArchive"];
const OLDEST: u32 = 6;
const NEWEST: u32 = 8;
// The first version whose list of blocks starts at a multiple of 16.
const ALIGNED: u32 = 7;
// More than any head takes, as it holds two short names of versions.
const MOST: u64 = 256;

const LIST_LAST: u32 = 0x80;
const ENCRYPTED: u32 = 0x1400;
// Later versions use this bit for padding.
const ENCRYPTED_FIRST: u32 = 0x200;

// What the engine pads the head to, and the list if the blocks follow it.
pub(crate) const ALIGNMENT: u64 = 16;

pub(crate) struct Head {
    pub(crate) engine: String,
    // The archive's own length, which its source can exceed.
    pub(crate) len: u64,
    // The packed and the full size of the list of blocks and files.
    pub(crate) list: (u32, u32),
    pub(crate) flags: u32,
    // Where it ends unpadded.
    end: u64,
    version: u32,
}

impl Head {
    pub(crate) fn read(mut source: &dyn ReadAt) -> Result<Head, Refused> {
        let (held, mut bytes) = (source.len(), Vec::new());
        (&mut source).range(0, held.min(MOST) as usize, &mut bytes)?;
        let mut c = Cursor::new(&bytes);
        match c.until_null() {
            Ok(MARK) => {}
            Ok(mark) if OLDER.contains(&mark) => return Err(Refused::unsupported("an archive older than UnityFS")),
            _ => return Err(Refused::Magic),
        }
        let version = c.be_u32()?;
        if !(OLDEST..=NEWEST).contains(&version) {
            return Err(Refused::Version(version));
        }
        c.until_null()?;
        let engine = String::from_utf8_lossy(c.until_null()?).into_owned();
        let (len, list, flags) = (c.be_u64()?, (c.be_u32()?, c.be_u32()?), c.be_u32()?);
        if flags & ENCRYPTED != 0 || version < ALIGNED && flags & ENCRYPTED_FIRST != 0 {
            return Err(Refused::unsupported("an encrypted archive"));
        }
        if len > held {
            return Err(Refused::Short);
        }
        Ok(Head { engine, len, list, flags, end: c.at() as u64, version })
    }

    // Returns where the head could end. Some games align it in a version that does not.
    pub(crate) fn ends(&self) -> impl Iterator<Item = u64> {
        let aligned = self.end.next_multiple_of(ALIGNMENT);
        [Some(self.end).filter(|&end| self.version < ALIGNED && end != aligned), Some(aligned)].into_iter().flatten()
    }

    // Whether what is padding in later engines is encryption in others of the same version.
    pub(crate) fn may_be_encrypted(&self) -> bool {
        self.flags & ENCRYPTED_FIRST != 0
    }

    pub(crate) fn list_is_last(&self) -> bool {
        self.flags & LIST_LAST != 0
    }
}
