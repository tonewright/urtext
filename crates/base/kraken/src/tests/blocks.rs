// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

#[test]
fn an_uncompressed_block_is_copied_a_quantum_under_each_header() {
    let len = QUANTUM + 100;
    let bytes: Vec<u8> = (0..len).map(|i| (i * 7 % 251) as u8).collect();
    let mut src = vec![0xCC, KRAKEN];
    src.extend_from_slice(&bytes[..QUANTUM]);
    src.extend_from_slice(&[0xCC, KRAKEN]);
    src.extend_from_slice(&bytes[QUANTUM..]);
    assert_eq!(decoded(&src, len).expect("decodes"), bytes);
}

#[test]
fn a_memset_quantum_fills_its_bytes() {
    let src = [0x8C, KRAKEN, 0x07, 0xFF, 0xFF, 0x5A];
    assert_eq!(decoded(&src, 300).expect("decodes"), vec![0x5A; 300]);
    assert_eq!(decoded(&src, QUANTUM).map(|made| made.len()), Ok(QUANTUM));
}

#[test]
fn the_most_a_block_makes_is_never_less_than_the_least_it_is_stored_in_gives() {
    let raw = [0xCC, KRAKEN, 0x5A];
    assert_eq!(decoded(&raw, 1).expect("decodes"), [0x5A]);
    assert!(most(raw.len() as u64) >= 1 && most(6) >= QUANTUM as u64 && most(100) < 1 << 24);
}

#[test]
fn a_quantum_as_long_as_its_bytes_is_stored() {
    let bytes: Vec<u8> = (0..64).map(|i| i as u8 ^ 0x33).collect();
    assert_eq!(decoded(&quantum(&bytes), 64).expect("decodes"), bytes);
}

#[test]
fn a_checksummed_quantum_skips_its_checksum() {
    let mut src = quantum(&stream(3, &[0x41], 20));
    src[1] |= 0x80;
    src.splice(5..5, [0xAB, 0xCD, 0xEF]);
    assert_eq!(decoded(&src, 20).expect("decodes"), vec![0x41; 20]);
}

#[test]
fn a_stored_chunk_and_an_entropy_chunk_share_a_quantum() {
    let len = CHUNK + 40;
    let first: Vec<u8> = (0..CHUNK).map(|i| (i % 253) as u8).collect();
    let mut payload = chunk(0, &first);
    payload.extend_from_slice(&stream(3, &[0x77], 40));
    let mut want = first;
    want.extend_from_slice(&[0x77; 40]);
    assert_eq!(decoded(&quantum(&payload), len).expect("decodes"), want);
}
