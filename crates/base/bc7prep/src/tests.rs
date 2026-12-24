// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

const CUE4PARSE: [(u64, usize, bool, bool, u64); 36] = [
    (1, 0, false, false, 0xdee4f2b6fc4abe16),
    (2, 0, false, true, 0xfd5e72812ac77398),
    (3, 0, true, false, 0x9e2300e8455cc3ff),
    (4, 0, true, true, 0xa206558336ba87dd),
    (5, 1, false, false, 0xeffaba448f152e70),
    (6, 1, false, true, 0xb09a4d9fa5cf1252),
    (7, 1, true, false, 0x13baa519bd09b391),
    (8, 1, true, true, 0x794935357094b73a),
    (9, 2, false, false, 0x24d3df7295a538b1),
    (10, 2, false, true, 0x414981331287a07f),
    (11, 2, true, false, 0xe0116cfae5b1169f),
    (12, 2, true, true, 0x76319763a7c443cf),
    (13, 3, false, false, 0x7a832ffd9362c5da),
    (14, 3, false, true, 0xb3d35b9d362b61d2),
    (15, 3, true, false, 0xf707a46ce39b1fed),
    (16, 3, true, true, 0x5eb5ff5ef969b46c),
    (17, 4, false, false, 0xc66fa71c7ea062e3),
    (18, 4, false, true, 0x5813d5273e02260c),
    (19, 4, true, false, 0x64bae3559f1507be),
    (20, 4, true, true, 0x7967dbb071860a54),
    (21, 5, false, false, 0x07e3f770b7351c42),
    (22, 5, false, true, 0x62efbfa7baa2ea15),
    (23, 5, true, false, 0x0ccea8edb72cf034),
    (24, 5, true, true, 0x8bdb14df11197861),
    (25, 6, false, false, 0x4b301faa13fcca0f),
    (26, 6, false, true, 0xe0e5fdb7d832395b),
    (27, 6, true, false, 0x9aad51cd3e25630d),
    (28, 6, true, true, 0x1c4e8c2ebb24c32f),
    (29, 7, false, false, 0xce280c357c7472d8),
    (30, 7, false, true, 0x8e993332e0dc06b5),
    (31, 7, true, false, 0x645727619992201a),
    (32, 7, true, true, 0xe55d5532c1fd5366),
    (33, 8, false, false, 0xf56d8ec5848d14b4),
    (34, 8, false, true, 0xd3a99dda07d20ec9),
    (35, 9, false, false, 0xc7127b04493053c4),
    (36, 9, false, true, 0xedcaea71e9277219),
];

struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn bytes(&mut self, n: usize) -> Vec<u8> {
        let mut out = Vec::with_capacity(n + 8);
        while out.len() < n {
            out.extend_from_slice(&self.next().to_le_bytes());
        }
        out.truncate(n);
        out
    }
}

fn payload(random: &mut Random, counts: &[u32; MODES], order: &[usize]) -> Vec<u8> {
    let mut out = Vec::new();
    for mode in 0..MODES {
        if mode == 9 {
            let mut left = counts[9];
            while left > 0 {
                let group = random.bytes(4);
                for _ in 0..random.next() % 3 + 1 {
                    if left == 0 {
                        break;
                    }
                    out.extend_from_slice(&group);
                    left -= 1;
                }
            }
        } else {
            out.extend(random.bytes(counts[mode] as usize * SIZES[mode]));
        }
    }
    let mut nibbles = vec![0u8; order.len().div_ceil(2)];
    for (i, &mode) in order.iter().enumerate() {
        nibbles[i / 2] |= if i % 2 == 0 { mode as u8 } else { (mode as u8) << 4 };
    }
    out.extend(nibbles);
    out
}

fn decoded(header: &Header, payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    Decoder::default().decode(header, payload, &mut out).expect("decodes");
    out
}

#[test]
fn every_mode_split_or_whole_in_either_colour_space_decodes_as_cue4parse_does() {
    for (seed, mode, split, switched, digest) in CUE4PARSE {
        let mut random = Random(0x9e37_79b9_7f4a_7c15u64.wrapping_mul(seed));
        let mut modes = [0; MODES];
        modes[mode] = 37;
        let flags = if split { 1 << mode } else { 0 } | if switched { SWITCH_COLOURSPACE } else { 0 };
        let payload = payload(&mut random, &modes, &[mode; 37]);
        assert_eq!(fnv1a(&decoded(&Header { modes, flags }, &payload)), digest, "mode {mode} split {split} switched {switched}");
    }
}

#[test]
fn blocks_of_every_mode_interleaved_return_to_their_places() {
    let mut random = Random(0x9e37_79b9_7f4a_7c15u64.wrapping_mul(1000));
    let mut modes = [0; MODES];
    let mut order = Vec::new();
    for (mode, count) in modes.iter_mut().enumerate() {
        *count = 3 + (random.next() % 9) as u32;
        order.extend(std::iter::repeat_n(mode, *count as usize));
    }
    for i in (1..order.len()).rev() {
        order.swap(i, (random.next() % (i as u64 + 1)) as usize);
    }
    let header = Header { modes, flags: 0xff | SWITCH_COLOURSPACE };
    assert_eq!(modes, [5, 11, 7, 6, 5, 8, 4, 11, 8, 6]);
    let out = decoded(&header, &payload(&mut random, &modes, &order));
    assert_eq!((out.len(), fnv1a(&out)), (1136, 0x168c3ec7bd83065a));
}

#[test]
fn a_payload_shorter_than_its_header_says_is_refused() {
    let header = Header { modes: [0, 0, 0, 0, 0, 0, 0, 0, 2, 0], flags: 0 };
    assert_eq!(header.payload_len(), 33);
    assert_eq!(Decoder::default().decode(&header, &[8; 32], &mut Vec::new()), Err(Refused::Short));
}

#[test]
fn nibbles_counting_a_mode_otherwise_than_the_header_are_refused() {
    let header = Header { modes: [0, 0, 0, 0, 0, 0, 0, 0, 2, 0], flags: 0 };
    let mut payload = vec![0; 32];
    payload.push(0x98);
    assert_eq!(Decoder::default().decode(&header, &payload, &mut Vec::new()), Err(Refused::Counts));
}

#[test]
fn a_header_counting_no_block_holds_nothing_rearranged() {
    assert!(!Header { modes: [0; MODES], flags: SWITCH_COLOURSPACE }.rearranged());
    assert!(Header { modes: [0, 0, 0, 0, 0, 0, 0, 0, 0, 1], flags: 0 }.rearranged());
}

fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |state, &byte| (state ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3))
}
