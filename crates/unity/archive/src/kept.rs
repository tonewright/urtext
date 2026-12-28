// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::sync::{Arc, Weak};

use urtext_blocks::room;
use urtext_cursor::Refused;

// Objects that refer to each other, such as the joints of a skeleton, often lie in a few blocks by turns.
const MOST: usize = 16;
// Room for 16 of 256 KB, twice what the engine cuts to. A block of LZMA can be a whole archive, and is then the only one
// kept.
const MOST_BYTES: usize = 4 << 20;

// The blocks that were decoded last, the latest at the end.
#[derive(Default)]
pub(crate) struct Kept(Vec<Block>);

struct Block {
    // The token of its archive, which is gone once nothing can ask for the block again, and its index there.
    archive: Weak<()>,
    index: usize,
    bytes: Vec<u8>,
}

impl Kept {
    pub(crate) fn find(&mut self, archive: &Arc<()>, index: usize) -> Option<&[u8]> {
        let n = self.0.iter().rposition(|block| block.index == index && block.archive.as_ptr() == Arc::as_ptr(archive))?;
        self.0[n..].rotate_left(1);
        self.0.last().map(|block| &*block.bytes)
    }

    // Keeps a block of `size` bytes that `decode` writes, in the place of those of closed archives and of the oldest.
    pub(crate) fn keep(&mut self, archive: &Arc<()>, index: usize, size: usize, decode: impl FnOnce(&mut [u8]) -> Result<(), Refused>) -> Result<&[u8], Refused> {
        let mut bytes = Vec::new();
        self.0.retain_mut(|block| {
            let open = block.archive.strong_count() > 0;
            if !open {
                bytes = std::mem::take(&mut block.bytes);
            }
            open
        });
        let mut held = self.0.iter().map(|block| block.bytes.len()).sum::<usize>();
        while self.0.len() >= MOST || !self.0.is_empty() && held.saturating_add(size) > MOST_BYTES {
            bytes = self.0.remove(0).bytes;
            held -= bytes.len();
        }
        // Most blocks of a game are of one size. Another buffer would take more memory than its block.
        if bytes.capacity() != size {
            bytes = Vec::new();
            room(&mut bytes, size)?;
        }
        decode(&mut bytes)?;
        self.0.push(Block { archive: Arc::downgrade(archive), index, bytes });
        Ok(&self.0[self.0.len() - 1].bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keep(kept: &mut Kept, archive: &Arc<()>, index: usize, size: usize) {
        kept.keep(archive, index, size, |out| {
            out.fill(index as u8);
            Ok(())
        }).expect("has room");
    }

    #[test]
    fn the_blocks_used_last_are_kept_up_to_a_number_and_a_size() {
        let (mut kept, archive, other) = (Kept::default(), Arc::default(), Arc::default());
        (0..MOST).for_each(|index| keep(&mut kept, &archive, index, 9));
        assert_eq!(kept.find(&archive, 0), Some(&[0; 9][..]));
        keep(&mut kept, &archive, MOST, 5);
        assert_eq!([0, 1, MOST].map(|index| kept.find(&archive, index).map(<[u8]>::len)), [Some(9), None, Some(5)]);
        assert_eq!(kept.find(&other, 0), None);
        keep(&mut kept, &other, 0, MOST_BYTES - 9);
        assert_eq!([(&archive, 0), (&archive, MOST), (&other, 0)].map(|(archive, index)| kept.find(archive, index).map(<[u8]>::len)), [None, Some(5), Some(MOST_BYTES - 9)]);
        keep(&mut kept, &other, 1, MOST_BYTES + 1);
        assert_eq!(kept.0.len(), 1);
        assert_eq!(kept.keep(&other, 2, 4, |_| Err(Refused::Corrupt)), Err(Refused::Corrupt));
        assert_eq!(kept.find(&other, 2), None);
    }

    #[test]
    fn a_block_of_a_closed_archive_gives_its_place() {
        let mut kept = Kept::default();
        for index in 0..5 {
            keep(&mut kept, &Arc::default(), index, 9);
        }
        assert_eq!(kept.0.len(), 1);
    }
}
