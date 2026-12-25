// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use urtext_blocks::{Blocks, Codec};

use kraken_fixtures::{huffman, stream, Back, Distances, Lz, Run};

const MOST_LZ: usize = 1 << 17;
const MOST_MADE: usize = 3 << 18;
const FEW_MADE: usize = 1 << 12;

/// Kraken's decoder: three bytes of the size asked for, then the block. Its answer depends on neither what its buffers
/// held before nor what the room it fills did. Few sizes are of more than one chunk, as those are the slow ones.
pub fn kraken(input: &[u8]) -> bool {
    let Some((size, block)) = input.split_first_chunk::<3>() else { return false };
    let most = if size[2] < 0xf0 { FEW_MADE } else { MOST_MADE };
    let size = u32::from_le_bytes([size[0], size[1], size[2] & 0xf, 0]) as usize % (most + 1);
    let mut decoder = kraken::Decoder::default();
    let (mut first, mut second) = (vec![0; size], vec![0xa5; size]);
    let made = decoder.decode(block, &mut first);
    assert_eq!(made, decoder.decode(block, &mut second));
    if made.is_ok() {
        assert_eq!(made, Ok(size));
        assert!(first == second && size as u64 <= kraken::most(block.len() as u64));
    }
    made.is_ok()
}

/// Kraken's decoder over a block that is right: the runs and literals the bytes spell, written as LZ and decoded to what
/// they say byte by byte.
pub fn runs(input: &[u8]) -> bool {
    let Some((&[flags, scale, count], rest)) = input.split_first_chunk::<3>() else { return false };
    let Some((spelled, tail)) = rest.split_at_checked(usize::from(count) * 5) else { return false };
    let long = |byte: u8| usize::from(byte).max(usize::from(byte).saturating_sub(200) * 97);
    let mut lz = Lz { first: [7; 8], literals: Vec::new(), runs: Vec::new(), delta: flags & 1 != 0, distances: Distances::Plain };
    if flags & 2 != 0 {
        lz.distances = Distances::Scaled(scale % 128 + 1);
    }
    let (mut at, mut taken) = (lz.first.len(), 0);
    for run in spelled.chunks_exact(5) {
        let (literals, matched) = (long(run[0]), long(run[1]) + 2);
        at += literals;
        let back = match run[2] {
            recent @ 0..3 => Back::Recent(usize::from(recent)),
            _ => Back::Stated((8 + u32::from_le_bytes([run[2], run[3], run[4], 0]) as usize % (at - 7)) as u32),
        };
        (at, taken) = (at + matched, taken + literals);
        lz.runs.push(Run { literals, back, matched });
    }
    lz.literals = tail.iter().copied().cycle().take(if tail.is_empty() { 0 } else { taken + tail.len() }).collect();
    let Some(want) = lz.decoded() else { return false };
    let block = match flags >> 2 & 3 {
        0 => lz.block(),
        halves => lz.packed(&|bytes| huffman(bytes, halves == 1).unwrap_or_else(|| stream(0, bytes, 0))),
    };
    if want.len() > MOST_LZ || block.len() >= want.len() {
        return false;
    }
    let mut made = vec![0xa5; want.len()];
    assert_eq!(kraken::Decoder::default().decode(&block, &mut made), Ok(want.len()));
    assert!(made == want);
    true
}

/// LZ4's decoder: three bytes of the size asked for, then the block.
pub fn lz4(input: &[u8]) -> bool {
    let Some((size, block)) = input.split_first_chunk::<3>() else { return false };
    let size = u32::from_le_bytes([size[0], size[1], size[2], 0]) as usize;
    if size as u64 > lz4_block::most(block.len() as u64) {
        return false;
    }
    let (mut first, mut second) = (vec![0; size], vec![0xa5; size]);
    let read = lz4_block::decode(block, &mut first);
    assert_eq!(read, lz4_block::decode(block, &mut second));
    assert!(read.is_err() || first == second);
    read.is_ok()
}

/// The codecs a container may name beside Oodle: a byte choosing one, three of the size asked for, then the block. A
/// decoder that a block has spoilt reads the next as a new one does.
pub fn blocks(input: &[u8]) -> bool {
    let Some((&[codec, low, high, higher], block)) = input.split_first_chunk::<4>() else { return false };
    let codec = [Codec::Lz4, Codec::Zlib, Codec::Gzip, Codec::Zstd][usize::from(codec % 4)];
    let size = u32::from_le_bytes([low, high, higher, 0]) as usize;
    if size as u64 > codec.most(block.len() as u64) {
        return false;
    }
    let mut decoder = Blocks::default();
    let (mut first, mut second) = (vec![0; size], vec![0xa5; size]);
    let read = decoder.decode(codec, block, &mut first);
    assert_eq!(read, decoder.decode(codec, block, &mut second));
    assert!(read.is_err() || first == second);
    read.is_ok()
}

/// BC7Prep undone: a byte each mode's count is shifted by, the flags, a byte a mode, then the payload.
pub fn bc7(input: &[u8]) -> bool {
    let Some((head, payload)) = input.split_first_chunk::<{ 5 + bc7prep::MODES }>() else { return false };
    let flags = u32::from_le_bytes([head[1], head[2], head[3], head[4]]);
    let modes = std::array::from_fn(|mode| u32::from(head[5 + mode]) << (head[0] % 25));
    let header = bc7prep::Header { modes, flags };
    let mut decoder = bc7prep::Decoder::default();
    let (mut first, mut second) = (Vec::new(), vec![0xa5; 64]);
    let undone = decoder.decode(&header, payload, &mut first);
    assert_eq!(undone, decoder.decode(&header, payload, &mut second));
    if undone.is_ok() {
        assert!(first == second && first.len() == header.blocks() * 16);
    }
    undone.is_ok()
}
