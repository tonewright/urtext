// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;
use kraken_fixtures::{gathered, Back, Distances, Leviathan, Run, Written};

pub(super) fn short(written: Written, apart: bool) -> Leviathan {
    let run = |literals, back, matched| Run { literals, back, matched };
    let runs = vec![run(1, Back::Recent(0), 8), run(2, Back::Stated(9), 9), run(0, Back::Stated(15), 40), run(3, Back::Recent(1), 2), run(0, Back::Stated(20), 5), run(6, Back::Recent(6), 300)];
    Leviathan { before: b"ABCDEFGH".to_vec(), literals: (0..40u32).map(|n| (n * 11 % 71) as u8).collect(), runs, written, apart, distances: Distances::Plain }
}

fn long(written: Written, apart: bool, distances: Distances) -> Leviathan {
    let short = short(written, apart);
    let more = [Run { literals: 400, back: Back::Stated(300), matched: 700 }, Run { literals: 17, back: Back::Recent(5), matched: 8 }];
    let runs: Vec<Run> = short.runs.iter().chain(&more).cycle().take(80).copied().collect();
    let taken: usize = runs.iter().map(|run| run.literals).sum();
    Leviathan { literals: (0..taken + 300).map(|n| (n * n % 97) as u8).collect(), runs, distances, ..short }
}

#[test]
fn a_leviathan_block_decodes_whichever_way_its_literals_are_written_and_its_commands_and_streams_are_packed() {
    for written in Written::ALL {
        for apart in [false, true] {
            for made in [short(written, apart), long(written, apart, Distances::Plain), long(written, apart, Distances::Scaled(1)), long(written, apart, Distances::Scaled(5)), Leviathan { before: ground(), ..long(written, apart, Distances::Plain) }] {
                if too_long(made.before.len()) || (cfg!(miri) && apart && made.runs.len() > 6) {
                    continue;
                }
                for made in [made.block(), made.made(&packed(false)), made.made(&packed(true))].into_iter().take(if cfg!(miri) { 1 } else { 3 }) {
                    let (want, block) = made.expect("matches inside the block");
                    assert!(decoded(&block, want.len()) == Ok(want), "{written:?} {apart}");
                }
            }
        }
    }
}

#[test]
fn a_leviathan_match_longer_than_it_is_far_is_refused_nearer_than_eight_bytes() {
    for (back, matched, taken) in [(5, 5, true), (5, 6, false), (1, 2, false), (8, 40, true)] {
        let run = Run { literals: 1, back: Back::Stated(back), matched };
        let made = Leviathan { runs: vec![run, Run { literals: 0, back: Back::Stated(8), matched: 300 }], distances: Distances::Scaled(1), ..short(Written::Whole, false) };
        let (want, block) = made.block().expect("matches inside the block");
        assert_eq!(decoded(&block, want.len()).is_ok(), taken, "{back} {matched}");
    }
}

#[test]
fn several_streams_are_gathered_from_interleaved_ones_each_to_its_own_end() {
    let files = [vec![1; 300], (0..200).map(|n| n / 50).collect::<Vec<u8>>()];
    let outs: [&[(usize, u32)]; 4] = [&[(0, 128), (1, 3)], &[], &[(1, 197)], &[(0, 171), (0, 1)]];
    let want = [[vec![1; 128], vec![0; 3]].concat(), vec![], files[1][3..].to_vec(), vec![1; 172]];
    let files: Vec<Vec<u8>> = files.iter().map(|file| stream(0, file, 0)).collect();
    for narrow in [false, true] {
        let src = gathered(&files, &outs, narrow);
        let (mut out, mut lens, mut scratch) = (vec![0; 500], [0; 4], vec![0; SCRATCH]);
        assert_eq!(entropy::arrays(&src, 0, src.len(), &mut out, &mut lens, &mut scratch, 0), Ok(src.len()));
        assert_eq!((lens, &out[..]), ([131, 0, 197, 172], &want.concat()[..]));
        let few_picks = gathered(&files, &outs[1..3], narrow);
        assert!(entropy::arrays(&few_picks, 0, few_picks.len(), &mut out, &mut [0; 16], &mut scratch, 0).is_err(), "fewer ends than streams");
        let mut few = [0; 3];
        assert!(entropy::arrays(&src, 0, src.len(), &mut out, &mut few, &mut scratch, 0).is_err(), "an end left over");
        let bare = gathered(&files, &[outs[0], outs[2], &[(0, 172)], &[]], narrow);
        assert!(entropy::arrays(&bare, 0, bare.len(), &mut out, &mut few, &mut scratch, 0).is_err(), "an empty end left over");
    }
}
