// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;
use kraken_fixtures::{arrays, huffman};

#[test]
fn a_run_length_stream_copies_and_repeats_as_its_commands_say() {
    let src = quantum(&stream(3, &[0, b'x', b'a', b'b', 0xFD, 0x01], 17));
    let mut want = b"ab".to_vec();
    want.extend_from_slice(&[b'x'; 15]);
    assert_eq!(decoded(&src, 17).expect("decodes"), want);
}

#[test]
fn a_huffman_stream_decodes_in_three_streams_or_six_however_many_symbols_it_holds() {
    for (symbols, size) in [(1, 50), (2, 30), (3, 31), (40, 400), (200, 4_001)] {
        let bytes: Vec<u8> = (0..size).map(|n: usize| (n * n / 3 % symbols) as u8 ^ 0xa5).collect();
        for halves in [false, true] {
            let src = quantum(&huffman(&bytes, halves).expect("shorter"));
            assert!(decoded(&src, size) == Ok(bytes.clone()), "{symbols} in {size}");
        }
    }
}

#[test]
fn arrays_gather_their_picks_from_each_file_in_turn() {
    let files = [vec![1; 300], vec![2; 41], (0..200).map(|n| n / 50).collect::<Vec<u8>>()];
    let streams: Vec<Vec<u8>> = files.iter().map(|file| huffman(file, false).expect("shorter")).collect();
    let picks = [(0, 256), (2, 1), (1, 40), (2, 199), (0, 44), (1, 1)];
    let mut at = [0; 3];
    let want: Vec<u8> = picks.iter().flat_map(|&(file, len)| {
        at[file] += len as usize;
        files[file][at[file] - len as usize..at[file]].to_vec()
    }).collect();
    for narrow in [false, true] {
        assert_eq!(decoded(&quantum(&arrays(&streams, &picks, narrow)), want.len()), Ok(want.clone()));
    }
}

#[test]
fn nested_streams_decode_one_after_another() {
    let mut packed = vec![2];
    packed.extend(stream(0, b"hello", 0));
    packed.extend(stream(3, b"z", 30));
    let src = quantum(&stream(5, &packed, 35));
    let mut want = b"hello".to_vec();
    want.extend_from_slice(&[b'z'; 30]);
    assert_eq!(decoded(&src, 35).expect("decodes"), want);
}
