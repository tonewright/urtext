// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

const COMMANDS: [(usize, usize, usize); 3] = [(1, 16, 8), (1, 16, 8), (1, 8, 16)];

pub(super) fn payload() -> Vec<u8> {
    let mut payload = b"ABCDEFGH".to_vec();
    payload.extend(stream(0, b"pqrST", 0));
    payload.extend(stream(0, &[0x39, 0x39, 0xD9], 0));
    payload.extend(stream(0, &[0x08], 0));
    payload.extend(stream(0, &[], 0));
    payload.extend([0x00, 0x80]);
    payload
}

fn model(delta: bool) -> Vec<u8> {
    let mut out = b"ABCDEFGH".to_vec();
    let mut lits = b"pqrST".iter();
    let mut last = 8;
    let mut literal = |out: &mut Vec<u8>, last: usize| {
        let lit = *lits.next().expect("a literal");
        out.push(if delta { lit.wrapping_add(out[out.len() - last]) } else { lit });
    };
    for (count, matched, back) in COMMANDS {
        for _ in 0..count {
            literal(&mut out, last);
        }
        for _ in 0..matched {
            out.push(out[out.len() - back]);
        }
        last = back;
    }
    literal(&mut out, last);
    literal(&mut out, last);
    out
}

#[test]
fn an_lz_chunk_copies_its_literals_and_matches_at_recent_and_stated_distances() {
    let want = model(false);
    assert_eq!(decoded(&quantum(&chunk(1, &payload())), want.len()).expect("decodes"), want);
}

#[test]
fn an_lz_chunk_of_delta_literals_adds_each_to_the_byte_its_last_match_stood_back() {
    let want = model(true);
    assert_eq!(decoded(&quantum(&chunk(0, &payload())), want.len()).expect("decodes"), want);
}

#[test]
fn a_command_past_the_last_literal_of_a_block_is_refused_reading_nothing_beyond_it() {
    let mut src = vec![0x8C, KRAKEN, 0x00, 0x00, 0x16, 0x88, 0x00, 0x14];
    src.extend(b"ABCDEFGH");
    src.extend([0x00, 0x00, 0x00, 0x80, 0x01, 0x00, 0x00, 0x00, 0x00, 0x80, 0x00, 0x80]);
    assert!(decoded(&src, 64).is_err());
}
