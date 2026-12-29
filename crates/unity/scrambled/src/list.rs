// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use read_at::ReadAt;
use urtext_archive::{Archive, Listing, Unpacker};
use urtext_blocks::Codec;
use urtext_cursor::{Cursor, Ranges, Refused};

use crate::tables::PACKED;
use crate::ScrambleTables;

const MARK: &[u8] = b"mhy1";
const OLDER: &[u8] = b"mhy0";
const HEAD: usize = 8;
// Read at once, as it holds the head and the list of most archives.
const FIRST: u64 = 1024;
// Where the size of the list begins. Its first bytes are not scrambled, as the stream begins later.
const LIST: usize = 48;
const STREAMED: usize = 52;
const NAME: usize = 0x105;
// The bytes read at a time in the zeros between two archives, which few have.
const GAP_READ: u64 = 4096;

/// Reads what each archive in `source` holds, but none of its files, and gives it to `take` with the `unpacker`. A file holds
/// any number of archives, one after another. It stops at the first error, whether its own or one that `take` returns.
/// Many are of a few KB, so give it a source that [reads ahead](read_at::Ahead).
///
/// Fails with [`Refused::Magic`] for a file of another kind, and with [`Refused::NoKey`] without the tables that scrambled it.
pub fn archives(source: &dyn ReadAt, tables: Option<&ScrambleTables>, unpacker: &mut Unpacker, take: &mut dyn FnMut(Archive, &mut Unpacker) -> Result<(), Refused>) -> Result<(), Refused> {
    let mut next = Some(0);
    while let Some(at) = next {
        let archive = archive(source, at, tables, unpacker).map_err(|why| match why {
            // The tables opened the archives before it.
            Refused::Magic | Refused::NoKey(_) if at > 0 => Refused::Malformed("what follows an archive"),
            why => why,
        })?;
        let end = archive.place().end;
        // Before what follows is looked for, so that a source is read forward.
        take(archive, unpacker)?;
        next = filled(source, end)?;
    }
    Ok(())
}

/// Reads what the archive that begins at offset `at` of `source` holds, as [`archives`] does for each. [`Archive::place`]
/// says where an archive begins.
pub fn archive(mut source: &dyn ReadAt, at: u64, tables: Option<&ScrambleTables>, unpacker: &mut Unpacker) -> Result<Archive, Refused> {
    let (len, mut bytes) = (source.len(), Vec::new());
    (&mut source).range(at, len.saturating_sub(at).min(FIRST) as usize, &mut bytes)?;
    let mut c = Cursor::new(&bytes);
    match c.take(4) {
        Ok(MARK) => {}
        Ok(OLDER) => return Err(Refused::unsupported("a scrambled archive marked mhy0")),
        _ => return Err(Refused::Magic),
    }
    let (size, tables) = (c.u32()?, &tables.ok_or(Refused::NoKey(None))?.0);
    let whole = (size as usize).checked_add(HEAD).ok_or(Refused::Short)?;
    if whole > bytes.len() {
        (&mut source).range(at, whole, &mut bytes)?;
    }
    let head = &mut bytes[HEAD..whole];
    if head.len() < STREAMED {
        return Err(Refused::Malformed("the size of an archive's head"));
    }
    tables.restore(head, STREAMED).ok_or(Refused::NoKey(None))?;
    let mut c = Cursor::new(head);
    c.skip(LIST)?;
    let (size, packed) = (long(&mut c)?, c.take(c.left())?);
    // Nothing states the codec, but only one of the two has a mark.
    let codec = if Codec::marked(packed) == Some(Codec::Oodle) { Codec::Oodle } else { Codec::Lz4 };
    let listing = listing(&Listing::unpack(unpacker, Some(codec), packed, size)?, codec)?;
    let first = at + whole as u64;
    let end = first + listing.stored();
    if end > len {
        return Err(Refused::Short);
    }
    listing.archive(String::new(), at..end, first, Some(tables.clone()))
}

// Returns the offset of the first byte from `at` that is not zero. Most archives follow each other without a gap, so one byte
// is read first: a source that reads ahead would pass the start of the next archive with more.
fn filled(mut source: &dyn ReadAt, mut at: u64) -> Result<Option<u64>, Refused> {
    let (len, mut step, mut bytes) = (source.len(), 1, Vec::new());
    while at < len {
        (&mut source).range(at, (len - at).min(step) as usize, &mut bytes)?;
        step = GAP_READ;
        if let Some(zeros) = bytes.iter().position(|&byte| byte != 0) {
            return Ok(Some(at + zeros as u64));
        }
        at += bytes.len() as u64;
    }
    Ok(None)
}

pub(crate) fn listing(bytes: &[u8], codec: Codec) -> Result<Listing, Refused> {
    let (mut c, mut listing) = (Cursor::new(bytes), Listing::default());
    let files = short(&mut c)?;
    for _ in 0..c.counted(files as usize, NAME + 14)? {
        let path = Cursor::new(c.take(NAME)?).until_null().map_err(|_| Refused::Malformed("the name of a file"))?;
        let (serialized, at, size) = (c.u8()? != 0, short(&mut c)?, long(&mut c)?);
        listing.entry(path, at.into(), size.into(), serialized)?;
    }
    let blocks = short(&mut c)?;
    for _ in 0..c.counted(blocks as usize, 13)? {
        let (stored, size) = (short(&mut c)?, long(&mut c)?);
        if (stored as usize) < PACKED {
            return Err(Refused::Malformed("a block's size"));
        }
        listing.block(size, stored, Some(codec))?;
    }
    if c.left() > 0 { Err(Refused::Malformed("the length of an archive's list")) } else { Ok(listing) }
}

// A number is written in one of two ways, its bytes out of order among others that mean nothing.
fn short(c: &mut Cursor) -> Result<u32, Refused> {
    let bytes = c.array::<6>()?;
    Ok(u32::from_le_bytes([bytes[2], bytes[4], bytes[0], bytes[5]]))
}

fn long(c: &mut Cursor) -> Result<u32, Refused> {
    let bytes = c.array::<7>()?;
    Ok(u32::from_le_bytes([bytes[1], bytes[6], bytes[3], bytes[2]]))
}
