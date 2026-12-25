// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;
use kraken_fixtures::{Back, Distances, Lz, Run};

pub(super) fn short(delta: bool) -> Lz {
    let run = |back, matched| Run { literals: 1, back, matched };
    Lz { before: b"ABCDEFGH".to_vec(), literals: b"pqrST".to_vec(), runs: vec![run(Back::Recent(0), 16), run(Back::Recent(0), 16), run(Back::Stated(16), 8)], delta, distances: Distances::Plain }
}

fn long(delta: bool, distances: Distances) -> Lz {
    let run = |literals, back, matched| Run { literals, back, matched };
    let runs = [run(2, Back::Recent(0), 2), run(20, Back::Stated(9), 40), run(0, Back::Stated(30), 5), run(300, Back::Recent(2), 16), run(3, Back::Recent(1), 700), run(9, Back::Recent(0), 6), run(1, Back::Stated(1000), 17)];
    let runs: Vec<Run> = runs.iter().cycle().take(20).copied().collect();
    let taken: usize = runs.iter().map(|run| run.literals).sum();
    Lz { before: b"ABCDEFGH".to_vec(), literals: (0..taken + 50).map(|n| (n * n % 7) as u8).collect(), runs, delta, distances }
}

#[test]
fn an_lz_block_decodes_to_its_literals_and_matches_whatever_its_streams_are_packed_in() {
    for delta in [false, true] {
        let after = Lz { before: ground(), ..long(delta, Distances::Plain) };
        for lz in [short(delta), long(delta, Distances::Plain), long(delta, Distances::Scaled(1)), long(delta, Distances::Scaled(12)), after] {
            let want = lz.decoded().expect("matches inside the block");
            if too_long(want.len()) {
                continue;
            }
            for block in [lz.block(), lz.packed(&packed(false)), lz.packed(&packed(true))] {
                assert!(decoded(&block, want.len()) == Ok(want.clone()), "{delta} {:?}", lz.distances);
            }
        }
    }
}

#[test]
fn a_match_nearer_than_eight_bytes_is_refused_where_it_is_longer_than_it_is_far() {
    for (back, matched, taken) in [(7, 30, false), (8, 30, true), (7, 8, false), (7, 7, true)] {
        let runs = vec![Run { literals: 1, back: Back::Stated(back), matched }, Run { literals: 0, back: Back::Stated(8), matched: 30 }];
        let lz = Lz { runs, distances: Distances::Scaled(1), ..short(false) };
        assert_eq!(decoded(&lz.block(), 43 + matched).is_ok(), taken, "{back} {matched}");
    }
}

#[test]
fn a_command_past_the_last_literal_of_a_block_is_refused_reading_nothing_beyond_it() {
    let mut src = vec![0x8C, KRAKEN, 0x00, 0x00, 0x16, 0x88, 0x00, 0x14];
    src.extend(b"ABCDEFGH");
    src.extend([0x00, 0x00, 0x00, 0x80, 0x01, 0x00, 0x00, 0x00, 0x00, 0x80, 0x00, 0x80]);
    assert!(decoded(&src, 64).is_err());
}
