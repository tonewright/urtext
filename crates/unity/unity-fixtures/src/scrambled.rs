// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::sync::LazyLock;

use aes::cipher::{BlockCipherDecrypt, KeyInit};
use aes::Aes128;

use crate::Archive;

const KEY: [u8; 8] = [9, 80, 71, 6, 255, 0, 33, 128];
const FACTORS: [u8; 8] = [1, 2, 3, 0x57, 0x83, 0xff, 14, 9];
const MARK: [u8; 16] = *b"mhynewec\x01\0\0\0\xff\xff\xff\xff";

// The byte that becomes another in a round, by its column.
static BEFORE: LazyLock<[[u8; 256]; 8]> = LazyLock::new(|| {
    let mut before = [[0; 256]; 8];
    for (column, byte) in (0..8).flat_map(|column| (0..=255).map(move |byte| (column, byte))) {
        before[column][usize::from(KEY[column] ^ substitute(column % 4, product(FACTORS[column], byte)))] = byte;
    }
    before
});

/// Returns made-up tables to scramble by, as the caller of a reader supplies them. No game holds them.
pub fn tables() -> [u8; 1344] {
    let substitutions = (0..4).flat_map(|row| (0..=255).map(move |byte| substitute(row, byte)));
    let bytes: Vec<u8> = (0..3).flat_map(order).chain(KEY).chain(FACTORS).chain(substitutions).chain(state()).collect();
    bytes.try_into().expect("all of them")
}

/// Returns `archive` as one that is scrambled by [`tables`]. Its version and its padding are not used.
pub fn scrambled(archive: &Archive) -> Vec<u8> {
    let packing = archive.packing.expect("a scrambled archive is packed");
    let content = archive.files.iter().flat_map(|file| &file.1).copied().collect::<Vec<u8>>();
    let blocks: Vec<_> = content.chunks(archive.block).map(|block| (block.len() as u32, scramble([&[7; 28][..], &packing.pack(block)].concat(), 36))).collect();
    let (mut list, mut at) = (short(archive.files.len() as u32).to_vec(), 0);
    for (name, bytes) in &archive.files {
        let mut held = name.as_bytes().to_vec();
        held.push(0);
        // What follows a name is not always zeros.
        held.resize(0x105, 0xee);
        list.extend(held);
        list.push(u8::from(!name.contains('.')));
        list.extend(short(at));
        list.extend(long(bytes.len() as u32));
        at += bytes.len() as u32;
    }
    list.extend(short(blocks.len() as u32));
    for (size, stored) in &blocks {
        list.extend(short(stored.len() as u32));
        list.extend(long(*size));
    }
    let head = scramble([&[7; 48][..], &long(list.len() as u32), &packing.pack(&list)].concat(), 52);
    let stored = blocks.into_iter().flat_map(|block| block.1);
    [&b"mhy1"[..], &(head.len() as u32).to_le_bytes(), &head].concat().into_iter().chain(stored).collect()
}

// Undoes, last first, each step of a reader.
fn scramble(mut bytes: Vec<u8>, streamed: usize) -> Vec<u8> {
    bytes[4..20].copy_from_slice(&MARK);
    let len = bytes.len().min(128);
    if len >= 36 {
        let (seed, ways): ([u8; 8], [u8; 8]) = (bytes[20..28].try_into().expect("8 bytes"), bytes[28..36].try_into().expect("8 bytes"));
        stream(&mut bytes[streamed.min(len)..len], seed, ways);
        let key: [u8; 16] = bytes[..16].try_into().expect("16 bytes");
        let mut block: [u8; 16] = bytes[20..36].try_into().expect("16 bytes");
        Aes128::new(&key.into()).decrypt_block((&mut block).into());
        bytes[20..36].copy_from_slice(&unmixed(block));
    }
    let mark = unmixed(MARK);
    bytes[4..20].copy_from_slice(&mark);
    bytes
}

fn unmixed(mut block: [u8; 16]) -> [u8; 16] {
    for round in 0..3 {
        let mut before = [0; 16];
        for (n, from) in order(round).enumerate() {
            before[usize::from(from)] = BEFORE[n % 8][usize::from(block[n])];
        }
        block = before;
    }
    block
}

fn stream(bytes: &mut [u8], seed: [u8; 8], ways: [u8; 8]) {
    let mut state = state();
    let mut j = 0;
    for i in 0..256 {
        j = (j + usize::from(state[i]) + usize::from(seed[i % 8])) % 256;
        state.swap(i, j);
    }
    let (mut i, mut j) = (0, 0);
    for byte in bytes {
        i = (i + 1) % 256;
        j = (j + usize::from(state[i])) % 256;
        state.swap(i, j);
        let key = state[(usize::from(state[i]) + usize::from(state[j])) % 256];
        *byte = match ways[i % 8] % 3 {
            0 => *byte ^ key,
            1 => byte.wrapping_add(key),
            _ => byte.wrapping_sub(key),
        };
    }
}

fn state() -> [u8; 256] {
    std::array::from_fn(|n| (n as u8).wrapping_mul(29) ^ 0x35)
}

fn order(row: usize) -> impl Iterator<Item = u8> {
    (0..16).map(move |n| ((n * 5 + row * 3 + 1) % 16) as u8)
}

fn substitute(row: usize, byte: u8) -> u8 {
    byte.wrapping_mul(row as u8 * 2 + 5).rotate_left(3) ^ 0x63
}

// Multiplies in the field that AES uses, by the powers of 3.
fn product(one: u8, other: u8) -> u8 {
    let times_3 = |byte: u8| byte ^ byte << 1 ^ if byte & 0x80 == 0 { 0 } else { 0x1b };
    let powers: Vec<u8> = std::iter::successors(Some(1), |&power| Some(times_3(power))).take(255).collect();
    let log = |byte| powers.iter().position(|&power| power == byte);
    match (log(one), log(other)) {
        (Some(one), Some(other)) => powers[(one + other) % 255],
        _ => 0,
    }
}

fn short(number: u32) -> [u8; 6] {
    let [a, b, c, d] = number.to_le_bytes();
    [c, 0xee, a, 0xee, b, d]
}

fn long(number: u32) -> [u8; 7] {
    let [a, b, c, d] = number.to_le_bytes();
    [0xee, a, d, c, 0xee, 0xee, b]
}
