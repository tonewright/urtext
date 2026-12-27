// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use read_at::ReadAt;
use urtext_blocks::{Blocks, Codec};
use urtext_cursor::{Cursor, Ranges, Refused};

use crate::head::Head;
use crate::{Archive, Listing};

const CODEC: u32 = 0x3f;
const ENCRYPTED: u32 = 0x100;
const SERIALIZED: u32 = 4;

impl Archive {
    /// Reads what an archive marked `UnityFS` holds, but none of its files. It reads versions 6 to 8, which Unity 5.3 to 6.6 write.
    ///
    /// Fails with [`Refused::Magic`] for a file of another kind, and with [`Refused::Version`] for another version.
    pub fn read(source: &dyn ReadAt) -> Result<Archive, Refused> {
        let head = Head::read(source)?;
        let mut refused = None;
        for end in head.ends() {
            let why = match Archive::placed(source, &head, end) {
                Ok(archive) => return Ok(archive),
                Err(why) => why,
            };
            // At the wrong place a list is noise, which rarely gives a reason such as these.
            if refused.is_none() || matches!(why, Refused::Unsupported(_) | Refused::Compression(_)) {
                refused = Some(why);
            }
        }
        Err(match refused.expect("a head ends somewhere") {
            Refused::Corrupt | Refused::Malformed(_) if head.may_be_encrypted() => Refused::unsupported("an archive that is encrypted or damaged"),
            why => why,
        })
    }

    // Reads the archive if its head ends at `end`.
    fn placed(mut source: &dyn ReadAt, head: &Head, end: u64) -> Result<Archive, Refused> {
        let packed = u64::from(head.list.0);
        let (list, stop) = match head.list_is_last() {
            true => (head.len.checked_sub(packed).ok_or(Refused::Short)?, head.len - packed),
            false => (end, head.len),
        };
        let (mut stored, mut bytes) = (Vec::new(), Vec::new());
        (&mut source).range(list, head.list.0 as usize, &mut stored)?;
        let size = u64::from(head.list.1);
        match codec(head.flags)? {
            Some(codec) => _ = Blocks::default().put(codec, &stored, size, 0..size, &mut bytes, 0)?,
            None if size == packed => bytes = stored,
            None => return Err(Refused::Malformed("the size of an archive's list")),
        }
        let listing = listing(&bytes)?;
        // A flag asks for padding here, but in some versions it means encryption. The length tells.
        let first = if head.list_is_last() { end } else { list + packed };
        let Some(first) = [first, first.next_multiple_of(16)].into_iter().find(|first| first + listing.stored() == stop) else {
            return Err(Refused::Malformed("an archive's length"));
        };
        listing.archive(head.engine.clone(), first, None)
    }
}

fn codec(flags: u32) -> Result<Option<Codec>, Refused> {
    Ok(match flags & CODEC {
        0 => None,
        1 => Some(Codec::Lzma),
        // The second packs better, and unpacks the same.
        2 | 3 => Some(Codec::Lz4),
        other => return Err(Refused::Compression(format!("type {other}"))),
    })
}

fn listing(bytes: &[u8]) -> Result<Listing, Refused> {
    let (mut c, mut listing) = (Cursor::new(bytes), Listing::default());
    // The hash of the content, which is often zeros.
    c.skip(16)?;
    for _ in 0..count(&mut c, 10)? {
        let (size, stored, flags) = (c.be_u32()?, c.be_u32()?, u32::from(c.be_u16()?));
        if flags & ENCRYPTED != 0 {
            return Err(Refused::unsupported("an encrypted archive"));
        }
        listing.block(size, stored, codec(flags)?)?;
    }
    for _ in 0..count(&mut c, 21)? {
        let (at, size, flags) = (c.be_u64()?, c.be_u64()?, c.be_u32()?);
        listing.entry(c.until_null()?, at, size, flags & SERIALIZED != 0)?;
    }
    Ok(listing)
}

// Reads a count of elements of at least `size` bytes each.
fn count(c: &mut Cursor, size: usize) -> Result<usize, Refused> {
    let count = c.be_u32()? as usize;
    if count > c.left() / size { Err(Refused::Malformed("a count")) } else { Ok(count) }
}
