// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use read_at::ReadAt;
use urtext_archive::{Archive, Listing};
use urtext_blocks::{Blocks, Codec};
use urtext_cursor::{Cursor, Ranges, Refused};

use crate::tables::PACKED;
use crate::ScrambleTables;

const MARK: &[u8] = b"mhy1";
const OLDER: &[u8] = b"mhy0";
const HEAD: u64 = 8;
// Where the size of the list begins. Its first bytes are not scrambled, as the stream begins later.
const LIST: usize = 48;
const STREAMED: usize = 52;
const NAME: usize = 0x105;
const STEP: u64 = 4096;

impl ScrambleTables {
    /// Reads what the archives in `source` hold, but none of their files. A file holds any number of archives, one after
    /// another.
    ///
    /// Fails with [`Refused::Magic`] for a file of another kind, and with [`Refused::NoKey`] if other tables scrambled it.
    pub fn archives(&self, source: &dyn ReadAt) -> Result<Vec<Archive>, Refused> {
        let (mut archives, mut blocks, mut at) = (Vec::new(), Blocks::default(), 0);
        while let Some(from) = if at == 0 { Some(0) } else { filled(source, at)? } {
            let (archive, end) = self.archive(source, from, &mut blocks).map_err(|why| match why {
                Refused::Magic if from > 0 => Refused::Malformed("what follows an archive"),
                why => why,
            })?;
            archives.push(archive);
            at = end;
        }
        Ok(archives)
    }

    // Reads the archive at offset `at`. Returns the offset where it ends too.
    fn archive(&self, mut source: &dyn ReadAt, at: u64, blocks: &mut Blocks) -> Result<(Archive, u64), Refused> {
        let (len, mut bytes) = (source.len(), Vec::new());
        (&mut source).range(at, (len - at).min(HEAD) as usize, &mut bytes)?;
        let mut c = Cursor::new(&bytes);
        match c.take(4) {
            Ok(MARK) => {}
            Ok(OLDER) => return Err(Refused::unsupported("a scrambled archive marked mhy0")),
            _ => return Err(Refused::Magic),
        }
        let size = c.u32()?;
        (&mut source).range(at + HEAD, size as usize, &mut bytes)?;
        if bytes.len() < STREAMED {
            return Err(Refused::Malformed("the size of an archive's head"));
        }
        self.0.restore(&mut bytes, STREAMED).ok_or(Refused::NoKey(None))?;
        let mut c = Cursor::new(&bytes);
        c.skip(LIST)?;
        let (size, packed) = (u64::from(long(&mut c)?), c.take(c.left())?);
        // Nothing states the codec, but only one of the two has a mark.
        let codec = if Codec::marked(packed) == Some(Codec::Oodle) { Codec::Oodle } else { Codec::Lz4 };
        let mut list = Vec::new();
        blocks.put(codec, packed, size, 0..size, &mut list, 0)?;
        let (listing, first) = (listing(&list, codec)?, at + HEAD + bytes.len() as u64);
        let end = first + listing.stored();
        if end > len {
            return Err(Refused::Short);
        }
        Ok((listing.archive(String::new(), first, Some(self.0.clone()))?, end))
    }
}

// Returns the offset of the first byte from `at` that is not zero.
fn filled(mut source: &dyn ReadAt, mut at: u64) -> Result<Option<u64>, Refused> {
    let (len, mut bytes) = (source.len(), Vec::new());
    while at < len {
        (&mut source).range(at, (len - at).min(STEP) as usize, &mut bytes)?;
        if let Some(zeros) = bytes.iter().position(|&byte| byte != 0) {
            return Ok(Some(at + zeros as u64));
        }
        at += bytes.len() as u64;
    }
    Ok(None)
}

pub(crate) fn listing(bytes: &[u8], codec: Codec) -> Result<Listing, Refused> {
    let (mut c, mut listing) = (Cursor::new(bytes), Listing::default());
    for _ in 0..count(&mut c, NAME + 14)? {
        let path = Cursor::new(c.take(NAME)?).until_null().map_err(|_| Refused::Malformed("the name of a file"))?;
        let (serialized, at, size) = (c.u8()? != 0, short(&mut c)?, long(&mut c)?);
        listing.entry(path, at.into(), size.into(), serialized)?;
    }
    for _ in 0..count(&mut c, 13)? {
        let (stored, size) = (short(&mut c)?, long(&mut c)?);
        if (stored as usize) < PACKED {
            return Err(Refused::Malformed("a block's size"));
        }
        listing.block(size, stored, Some(codec))?;
    }
    if c.left() > 0 { Err(Refused::Malformed("the length of an archive's list")) } else { Ok(listing) }
}

// Reads a count of elements of `size` bytes each.
fn count(c: &mut Cursor, size: usize) -> Result<u32, Refused> {
    let count = short(c)?;
    if count as usize > c.left() / size { Err(Refused::Malformed("a count")) } else { Ok(count) }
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
