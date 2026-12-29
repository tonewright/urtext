// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;
use kraken_fixtures::{quantum_of, Mermaid, Step, MERMAID};

pub(super) fn short(delta: bool) -> Mermaid {
    let steps = vec![Step::Short(3, Some(9), 15), Step::Short(0, None, 4), Step::Near(12, 95), Step::Short(7, None, 0), Step::Far(0, 8), Step::Literals(64)];
    Mermaid { before: b"ABCDEFGH".to_vec(), literals: (0..90u32).map(|n| (n * 7 % 23) as u8).collect(), halves: [steps, vec![]], size: 220, delta }
}

fn long(delta: bool, far: usize) -> Mermaid {
    let steps = [Step::Literals(700), Step::Short(5, Some(300), 11), Step::Near(501, 1_400), Step::Short(2, None, 15), Step::Literals(316), Step::Far(0, 9), Step::Near(12, 343)];
    // Its first literals are added to the bytes at the distance of the first half's last match.
    let second = [Step::Short(3, None, 5), Step::Far(65_536, 28), Step::Far(40, 29), Step::Short(1, Some(65_535), 3), Step::Far(1_234, 5_000), Step::Literals(64)];
    let halves = [steps.repeat(8), second.into_iter().chain(vec![Step::Far(9, 8); far]).collect::<Vec<_>>()];
    let literals = (1 << 17) - 8 - halves.iter().flatten().map(|step| step.matched()).sum::<usize>();
    Mermaid { before: b"ABCDEFGH".to_vec(), literals: (0..literals as u64).map(|n| (n * n % 19) as u8).collect(), halves, size: 1 << 17, delta }
}

#[test]
fn a_mermaid_block_decodes_to_what_its_commands_say_in_either_half_whatever_its_streams_are_packed_in() {
    for delta in [false, true] {
        let after = Mermaid { literals: vec![1; (1 << 17) - 71_111], halves: [vec![Step::Far(9, 71), Step::Near(300, 65_465)], vec![Step::Far(65_545, 5_575)]], before: ground(), ..long(delta, 0) };
        for made in [short(delta), long(delta, 3), long(delta, 0xfff), after] {
            if too_long(made.size) {
                continue;
            }
            let want = made.decoded().expect("matches inside the block");
            for block in [made.block(), made.packed(&packed(false), true), made.packed(&packed(true), false)] {
                assert!(decoded(&block, want.len()) == Ok(want.clone()), "{delta} {}", want.len());
            }
        }
    }
}

#[test]
fn a_mermaid_command_that_makes_nothing_writes_nothing_past_the_end() {
    let steps = vec![Step::Near(8, 200), Step::Short(0, None, 0)];
    let made = Mermaid { literals: vec![], halves: [steps, vec![]], size: 208, ..short(false) };
    assert_eq!(decoded(&made.block(), 208), Ok(made.decoded().expect("matches inside the block")));
}

#[test]
fn a_mermaid_match_longer_than_it_is_far_is_refused_nearer_than_eight_bytes_as_is_one_before_its_block() {
    let made = |back, matched| Mermaid { literals: vec![5; 66], halves: [vec![Step::Short(2, Some(back), matched), Step::Near(8, 300), Step::Literals(64)], vec![]], size: 374 + matched, delta: false, before: vec![3; 8] };
    for (back, matched, taken) in [(5, 5, true), (5, 6, false), (8, 15, true), (10, 15, true), (11, 15, false), (0, 3, false)] {
        assert_eq!(decoded(&made(back, matched).block(), 374 + matched).is_ok(), taken, "{back} {matched}");
    }
    for (literals, taken) in [(5, true), (6, false)] {
        let steps = vec![Step::Short(2, Some(5), 5), Step::Short(literals, None, 5), Step::Near(8, 300), Step::Literals(64)];
        let made = Mermaid { literals: vec![5; 66 + literals], halves: [steps, vec![]], size: 384 + literals, ..short(true) };
        assert_eq!(decoded(&made.block(), made.size).is_ok(), taken, "{literals} literals added to bytes 5 back");
    }
    for (literals, taken) in [(5, true), (64, false)] {
        let made = Mermaid { literals: vec![5; literals], halves: [vec![Step::Near(8, 300), Step::Short(0, Some(5), 5)], vec![]], size: 313 + literals, ..short(true) };
        assert_eq!(decoded(&made.block(), made.size).is_ok(), taken, "{literals} literals after the last command");
    }
    let far = Mermaid { halves: [vec![Step::Far(1, 8)], vec![]], ..short(false) };
    assert_eq!(decoded(&far.block(), 220), Err(Refused::Corrupt("LZ offsets")));
}

#[test]
#[cfg_attr(miri, ignore = "twelve million bytes")]
fn a_mermaid_distance_past_twelve_million_bytes_takes_a_fourth_byte() {
    let begin = 48 * QUANTUM;
    let mut src: Vec<u8> = (1..=48).flat_map(|fill| [0x0c, MERMAID, 0x07, 0xff, 0xff, fill]).collect();
    let last = src.len();
    // One command: a match of 280 bytes from the start of the block. No literals.
    let payload = [&stream(0, &[], 0)[..], &stream(0, &[2], 0), &[0, 0, 0, 0x10, 0], &[0, 0, 0xc0, 0], &[251]].concat();
    src.extend(quantum_of(MERMAID, &chunk(1, &payload)));
    // The header of a block's only quantum says that a new window begins there.
    src[last] &= 0x7f;
    let mut out = vec![9; begin + 280];
    assert_eq!(Decoder::default().decode(&src, &mut out), Ok(()));
    assert_eq!(out[begin..], [1; 280]);
}
