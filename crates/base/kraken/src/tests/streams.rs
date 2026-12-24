// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

#[test]
fn a_run_length_stream_copies_and_repeats_as_its_commands_say() {
    let src = quantum(&stream(3, &[0, b'x', b'a', b'b', 0xFD, 0x01], 17));
    let mut want = b"ab".to_vec();
    want.extend_from_slice(&[b'x'; 15]);
    assert_eq!(decoded(&src, 17).expect("decodes"), want);
}

#[test]
fn a_huffman_stream_of_one_symbol_fills_its_bytes() {
    let src = quantum(&stream(2, &[0x00, 0x69, 0x40], 50));
    assert_eq!(decoded(&src, 50).expect("decodes"), vec![0xA5; 50]);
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
