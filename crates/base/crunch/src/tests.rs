// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crunch_fixtures::Packed;

use crate::codes::Bits;
use crate::palette::Palette;
use crate::{Blocks, Channel, Refused, Texture};

fn level(bytes: &[u8], n: usize) -> Option<Result<Vec<u8>, Refused>> {
    let mut out = vec![9; 5];
    let read = Texture::open(bytes).expect("opens").level(n, &mut out)?;
    Some(read.map(|()| out))
}

#[test]
fn every_level_gives_back_its_blocks() {
    // Of an even and an odd number of blocks each way, and down to less than one.
    for (width, height, levels) in [(64, 64, 7), (52, 20, 6), (20, 52, 1), (1, 1, 1), (3, 300, 2)] {
        for (alpha, skewed) in [(false, false), (true, false), (false, true), (true, true)] {
            let made = Packed { skewed, ..Packed::patterned(width, height, alpha, levels) };
            let (bytes, what) = (made.bytes(), format!("{width} by {height}, alpha {alpha}, skewed {skewed}"));
            let texture = Texture::open(&bytes).unwrap_or_else(|why| panic!("{what}: {why}"));
            assert_eq!((texture.width(), texture.height(), texture.levels()), (width.into(), height.into(), made.levels.len()));
            assert_eq!(texture.blocks(), if alpha { Blocks::Bc3 } else { Blocks::Bc1 });
            for (n, blocks) in made.levels.iter().enumerate() {
                assert!(level(&bytes, n) == Some(Ok(blocks.clone())), "level {n} of {what}");
            }
            assert_eq!(level(&bytes, made.levels.len()), None);
        }
    }
}

#[test]
fn another_kind_of_file_is_refused_by_name() {
    let bytes = Packed::patterned(8, 8, false, 1).bytes();
    let with = |at: usize, byte: u8| {
        let mut bytes = bytes.clone();
        bytes[at] = byte;
        Texture::open(&bytes).err()
    };
    assert_eq!(with(1, b'y'), Some(Refused::Mark));
    assert_eq!((with(18, 10), with(17, 6)), (Some(Refused::Format(10)), Some(Refused::Faces(6))));
    for at in [13, 15, 16] {
        assert_eq!(with(at, 0), Some(Refused::Corrupt("the head")), "{at}");
    }
    assert_eq!(with(16, 17), Some(Refused::Corrupt("the head")));
    assert_eq!(with(70, 1), Some(Refused::Corrupt("the place of a level")));
    assert_eq!(with(33, 0xff), Some(Refused::Corrupt("the place of a palette")));
}

#[test]
fn a_file_that_ends_early_is_refused() {
    for alpha in [false, true] {
        let bytes = Packed::patterned(32, 32, alpha, 1).bytes();
        let start = u32::from_be_bytes(*bytes[70..].first_chunk().expect("holds a level")) as usize;
        for len in 0..bytes.len() {
            let mut bytes = bytes[..len].to_vec();
            assert!(Texture::open(&bytes).is_err(), "{len}");
            // The same, if the head states the length that is there.
            if let Some(stated) = bytes.get_mut(6..10) {
                stated.copy_from_slice(&(len as u32).to_be_bytes());
            }
            match Texture::open(&bytes) {
                Ok(_) => assert_eq!((len >= start, level(&bytes, 0)), (true, Some(Err(Refused::Corrupt("a level")))), "{len}"),
                Err(_) => assert!(len < start, "{len}"),
            }
        }
    }
}

#[test]
fn a_part_that_ends_early_is_refused() {
    let bytes = Packed::patterned(64, 64, true, 1).bytes();
    // The low byte of the size of each palette's list, and of the tables.
    for (at, part) in [(38, "a palette"), (46, "a palette"), (54, "a palette"), (62, "a palette"), (66, "a table of codes")] {
        let mut bytes = bytes.clone();
        bytes[at] = bytes[at].checked_sub(1).expect("is not 0");
        assert_eq!(Texture::open(&bytes).err(), Some(Refused::Corrupt(part)), "{at}");
    }
}

#[test]
fn a_palette_of_fewer_entries_than_its_codes_name_is_refused() {
    let damaged = Some(Refused::Corrupt("a table of codes"));
    let bytes = Packed::patterned(64, 64, true, 1).bytes();
    for at in [40, 48, 56, 64] {
        let mut bytes = bytes.clone();
        bytes[at] -= 1;
        assert_eq!(Texture::open(&bytes).err(), damaged, "{at}");
    }
    // Tables without a code name none, but a block needs an entry.
    for (endpoints, selectors) in [(vec![], vec![0]), (vec![0], vec![])] {
        assert_eq!(Channel::new(Palette { endpoints, selectors }, &mut Bits::new(&[0; 8])).err(), damaged);
    }
}

#[test]
fn a_level_of_fewer_bits_than_words_takes_no_memory() {
    for alpha in [false, true] {
        let mut bytes = Packed::patterned(4, 4, alpha, 1).bytes();
        let start = u32::from_be_bytes(*bytes[70..].first_chunk().expect("holds a level")) as usize;
        let most = (bytes.len() - start) * 8 / if alpha { 2 } else { 1 };
        for (blocks, reserved) in [(most, true), (most + 1, false)] {
            bytes[12..14].copy_from_slice(&(4 * blocks as u16).to_be_bytes());
            let mut out = Vec::new();
            assert_eq!(Texture::open(&bytes).expect("opens").level(0, &mut out), Some(Err(Refused::Corrupt("a level"))));
            assert_eq!(out.capacity() > 0, reserved, "{blocks}");
        }
    }
}

#[test]
fn the_original_form_is_refused_by_name() {
    // Tables of so many symbols, each with a code of 9 bits.
    let tables = |symbols: &[usize]| {
        let table = |&symbols: &usize| format!("{symbols:014b}10101{}{}", "101".repeat(21), "01001".repeat(symbols));
        let bits: String = symbols.iter().map(table).collect();
        bits.as_bytes().chunks(8).map(|byte| byte.iter().enumerate().map(|(n, bit)| (bit - b'0') << (7 - n)).sum()).collect::<Vec<u8>>()
    };
    // Its symbols are pairs of differences from -3 to 3, or from -7 to 7, and the least that a first selector takes is 0 and 0.
    let colour = |selectors| Palette::colour((&tables(&[32, 64]), 0), (&tables(&[selectors]), 0)).err();
    let alpha = |selectors| Palette::alpha((&tables(&[256]), 0), (&tables(&[selectors]), 0)).err();
    assert_eq!((colour(16), alpha(64)), (None, None));
    assert_eq!((colour(3 + 3 * 7 + 1), alpha(7 + 7 * 15 + 1)), (Some(Refused::Original), Some(Refused::Original)));
}
