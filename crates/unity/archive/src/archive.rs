// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt;

use read_at::ReadAt;
use urtext_blocks::{Blocks, Codec};
use urtext_cursor::{Cursor, Ranges, Refused};

use crate::head::Head;

const CODEC: u32 = 0x3f;
const ENCRYPTED: u32 = 0x100;
const SERIALIZED: u32 = 4;

/// An opened archive: the files in it by name, without their bytes. [`Contents`](crate::Contents) reads those.
pub struct Archive {
    engine: String,
    entries: Vec<Entry>,
    // In order. The last is empty, and starts where the content ends.
    blocks: Vec<Block>,
}

/// A file in an archive.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Entry {
    /// The file's name, by which other files refer to it.
    pub path: String,
    /// The number of its bytes.
    pub size: u64,
    /// Whether it is a serialized file, and not the bytes of textures, meshes or sounds.
    pub serialized: bool,
    pub(crate) at: u64,
}

pub(crate) struct Block {
    // Where its bytes start in the archive's content.
    pub(crate) at: u64,
    // Where they are stored in the source.
    pub(crate) stored: u64,
    pub(crate) codec: Option<Codec>,
}

impl fmt::Debug for Archive {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Archive").field("engine", &self.engine).field("entries", &self.entries.len()).finish_non_exhaustive()
    }
}

impl Archive {
    /// Reads what an archive holds, but none of its files. It reads versions 6 to 8, which Unity 5.3 to 6.6 write.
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
        let mut c = Cursor::new(&bytes);
        // The hash of the content, which is often zeros.
        c.skip(16)?;
        let blocks = blocks(&mut c)?;
        let last = blocks.last().expect("holds the end");
        // A flag asks for padding here, but in some versions it means encryption. The length tells.
        let first = if head.list_is_last() { end } else { list + packed };
        let Some(first) = [first, first.next_multiple_of(16)].into_iter().find(|first| first + last.stored == stop) else {
            return Err(Refused::Malformed("an archive's length"));
        };
        let entries = entries(&mut c, last.at)?;
        let blocks = blocks.into_iter().map(|block| Block { stored: block.stored + first, ..block }).collect();
        Ok(Archive { engine: head.engine.clone(), entries, blocks })
    }

    /// The version of the engine that wrote the archive (`2019.4.41f1`), if the game did not strip or change it.
    pub fn engine(&self) -> &str {
        &self.engine
    }

    /// The files, in the order the archive lists them.
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// Returns the file named `path`.
    pub fn find(&self, path: &str) -> Option<&Entry> {
        self.entries.iter().find(|entry| entry.path == path)
    }

    // Returns the index of the block that holds the byte of the content at `at`.
    pub(crate) fn holding(&self, at: u64) -> usize {
        self.blocks.partition_point(|block| block.at <= at) - 1
    }

    pub(crate) fn blocks(&self) -> &[Block] {
        &self.blocks
    }

    // The size of the content.
    pub(crate) fn len(&self) -> u64 {
        self.blocks[self.blocks.len() - 1].at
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

fn blocks(c: &mut Cursor) -> Result<Vec<Block>, Refused> {
    let count = count(c, 10)?;
    let mut blocks = Vec::with_capacity(count + 1);
    let (mut at, mut stored) = (0u64, 0u64);
    for _ in 0..count {
        let (size, packed, flags) = (u64::from(c.be_u32()?), u64::from(c.be_u32()?), u32::from(c.be_u16()?));
        if flags & ENCRYPTED != 0 {
            return Err(Refused::unsupported("an encrypted archive"));
        }
        let codec = codec(flags)?;
        if codec.map_or(size != packed, |codec| size > codec.most(packed)) {
            return Err(Refused::Malformed("a block's size"));
        }
        blocks.push(Block { at, stored, codec });
        (at, stored) = (at + size, stored + packed);
    }
    blocks.push(Block { at, stored, codec: None });
    Ok(blocks)
}

fn entries(c: &mut Cursor, content: u64) -> Result<Vec<Entry>, Refused> {
    let mut room = content;
    (0..count(c, 21)?).map(|_| {
        let (at, size, flags) = (c.be_u64()?, c.be_u64()?, c.be_u32()?);
        let path = std::str::from_utf8(c.until_null()?).map_err(|_| Refused::Malformed("the name of a file"))?.to_string();
        at.checked_add(size).filter(|&end| end <= content).ok_or(Refused::Malformed("the place of a file"))?;
        // Files that overlap could cost their size many times over to read.
        room = room.checked_sub(size).ok_or(Refused::Malformed("the size of the files"))?;
        Ok(Entry { path, size, serialized: flags & SERIALIZED != 0, at })
    }).collect()
}

// Reads a count of elements of at least `size` bytes each.
fn count(c: &mut Cursor, size: usize) -> Result<usize, Refused> {
    let count = c.be_u32()? as usize;
    if count > c.left() / size { Err(Refused::Malformed("a count")) } else { Ok(count) }
}
