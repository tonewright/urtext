// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;
use kraken_fixtures::{huffman, Back, Distances, Lz, Run};

pub(super) fn short(delta: bool) -> Lz {
    let run = |back, matched| Run { literals: 1, back, matched };
    Lz { first: *b"ABCDEFGH", literals: b"pqrST".to_vec(), runs: vec![run(Back::Recent(0), 16), run(Back::Recent(0), 16), run(Back::Stated(16), 8)], delta, distances: Distances::Plain }
}

fn long(delta: bool, distances: Distances) -> Lz {
    let run = |literals, back, matched| Run { literals, back, matched };
    let runs = [run(2, Back::Recent(0), 2), run(20, Back::Stated(9), 40), run(0, Back::Stated(30), 5), run(300, Back::Recent(2), 16), run(3, Back::Recent(1), 700), run(1, Back::Stated(1000), 17)];
    let runs: Vec<Run> = runs.iter().cycle().take(20).copied().collect();
    let taken: usize = runs.iter().map(|run| run.literals).sum();
    Lz { first: *b"ABCDEFGH", literals: (0..taken + 50).map(|n| (n * n % 7) as u8).collect(), runs, delta, distances }
}

#[test]
fn an_lz_block_decodes_to_its_literals_and_matches_whatever_its_streams_are_packed_in() {
    let packed = |bytes: &[u8]| huffman(bytes, false).unwrap_or_else(|| stream(0, bytes, 0));
    let halved = |bytes: &[u8]| huffman(bytes, true).unwrap_or_else(|| stream(0, bytes, 0));
    for delta in [false, true] {
        for lz in [short(delta), long(delta, Distances::Plain), long(delta, Distances::Scaled(1)), long(delta, Distances::Scaled(12))] {
            let want = lz.decoded().expect("matches inside the block");
            for block in [lz.block(), lz.packed(&packed), lz.packed(&halved)] {
                assert!(decoded(&block, want.len()) == Ok(want.clone()), "{delta} {:?}", lz.distances);
            }
        }
    }
}

#[test]
fn a_match_nearer_than_the_eight_bytes_copied_at_once_is_refused() {
    for (back, taken) in [(7, false), (8, true)] {
        let lz = Lz { runs: vec![Run { literals: 1, back: Back::Stated(back), matched: 30 }], distances: Distances::Scaled(1), ..short(false) };
        assert_eq!(decoded(&lz.block(), 43).is_ok(), taken);
    }
}

#[test]
fn a_command_past_the_last_literal_of_a_block_is_refused_reading_nothing_beyond_it() {
    let mut src = vec![0x8C, KRAKEN, 0x00, 0x00, 0x16, 0x88, 0x00, 0x14];
    src.extend(b"ABCDEFGH");
    src.extend([0x00, 0x00, 0x00, 0x80, 0x01, 0x00, 0x00, 0x00, 0x00, 0x80, 0x00, 0x80]);
    assert!(decoded(&src, 64).is_err());
}
