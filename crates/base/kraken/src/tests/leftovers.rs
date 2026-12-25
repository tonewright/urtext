// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;
use kraken_fixtures::{Back, Distances, Leviathan, Lz, Mermaid, Run, Step, Written};
use std::cell::Cell;

const COMMANDS: usize = 1;

// The block `made` packs, stream number `which` written as `changed` leaves it.
fn altered(which: usize, changed: impl Fn(&mut Vec<u8>), made: impl Fn(&dyn Fn(&[u8]) -> Vec<u8>) -> Vec<u8>) -> Vec<u8> {
    let count = Cell::new(0);
    made(&|bytes| {
        let mut bytes = bytes.to_vec();
        if count.replace(count.get() + 1) == which {
            changed(&mut bytes);
        }
        stream(0, &bytes, 0)
    })
}

// The block with one byte more at its end, both its headers told.
fn longer(mut block: Vec<u8>) -> Vec<u8> {
    block.push(0);
    let (quantum, chunk) = (block.len() - 6, block.len() - 8);
    block[3..5].copy_from_slice(&(quantum as u16).to_be_bytes());
    block[6..8].copy_from_slice(&(chunk as u16).to_be_bytes());
    block
}

#[test]
fn a_block_that_leaves_a_literal_a_distance_or_a_length_over_is_refused_whichever_codec_wrote_it() {
    let refused = |block: &[u8], len: usize, what: &str| assert!(decoded(block, len).is_err(), "{what}");
    let run = |back, matched| Run { literals: 0, back, matched };
    let one_more = |bytes: &mut Vec<u8>| bytes.push(0);
    let one_less = |bytes: &mut Vec<u8>| bytes.truncate(bytes.len() - 1);

    // Without its last command, eight more literals make what it did, and what it took is left over.
    for (last, left) in [(run(Back::Stated(8), 8), "a distance"), (run(Back::Recent(0), 40), "a length")] {
        let runs = vec![run(Back::Recent(0), 300), last];
        let lz = |more| Lz { before: vec![3; 8], literals: vec![5; 9 + more], runs: runs.clone(), delta: false, distances: Distances::Plain };
        assert!(decoded(&lz(0).block(), 317 + last.matched).is_ok());
        refused(&altered(0, one_more, |pack| lz(0).packed(pack)), 317 + last.matched, "Kraken, a literal");
        refused(&altered(COMMANDS, one_less, |pack| lz(last.matched).packed(pack)), 317 + last.matched, left);

        let leviathan = |more| Leviathan { before: vec![3; 8], literals: vec![5; 9 + more], runs: runs.clone(), written: Written::Whole, apart: false, distances: Distances::Plain };
        let packed = |more: usize| move |pack: &dyn Fn(&[u8]) -> Vec<u8>| leviathan(more).made(pack).expect("matches inside the block").1;
        assert!(decoded(&packed(0)(&|bytes| stream(0, bytes, 0)), 317 + last.matched).is_ok());
        refused(&altered(2, one_more, packed(0)), 317 + last.matched, "Leviathan, a literal");
        refused(&altered(3, one_less, packed(last.matched)), 317 + last.matched, left);
    }

    for last in [Step::Short(0, Some(9), 8), Step::Far(0, 8), Step::Near(9, 91)] {
        let mermaid = |more| Mermaid { before: vec![3; 8], literals: vec![5; 9 + more], halves: [vec![Step::Near(8, 300), last], vec![]], size: 317 + last.matched(), delta: false };
        assert!(decoded(&mermaid(0).block(), 317 + last.matched()).is_ok());
        refused(&altered(0, one_more, |pack| mermaid(0).packed(pack, false)), 317 + last.matched(), "Mermaid, a literal");
        refused(&longer(mermaid(0).block()), 317 + last.matched(), "Mermaid, a length");
        refused(&altered(COMMANDS, one_less, |pack| mermaid(last.matched()).packed(pack, false)), 317 + last.matched(), "Mermaid, a distance");
    }
}

#[test]
fn a_way_of_writing_literals_or_commands_no_codec_has_is_refused() {
    let leviathan = leviathan::short(Written::Whole, true).block().expect("matches inside the block");
    for (block, len, mode) in [(lz::short(false).block(), 53, 2), (mermaid::short(false).block(), 220, 2), (leviathan.1.clone(), leviathan.0.len(), 6)] {
        assert!(decoded(&block, len).is_ok());
        let mut other = block;
        other[5] = other[5] & 0x87 | mode << 3;
        assert_eq!(decoded(&other, len), Err(Corrupt("LZ chunk")));
    }
    let mut other = leviathan.1;
    let flag = other.windows(2).position(|pair| pair == [0x83, 0x80]).expect("commands apart");
    other[flag] = 0x84;
    assert_eq!(decoded(&other, leviathan.0.len()), Err(Corrupt("LZ chunk's flags")));
}
