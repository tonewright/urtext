// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use urtext_blocks::{Blocks, Codec};

use kraken_fixtures::{coded, stream, Back, Distances, Leviathan, Lz, Mermaid, Run, Step, Written};

const MOST_LZ: usize = 1 << 17;
const MOST_MADE: usize = 3 << 18;
const HALF: usize = 1 << 16;
const FEW_MADE: usize = 1 << 12;

/// Runs the decoder of Oodle's codecs. The input is 3 bytes for the decoded size, then the block. The answer must not
/// depend on what the buffers held before. Few inputs ask for more than one chunk, as those are slow.
pub fn kraken(input: &[u8]) -> bool {
    let Some((size, block)) = input.split_first_chunk::<3>() else { return false };
    let most = if size[2] < 0xf0 { FEW_MADE } else { MOST_MADE };
    let size = u32::from_le_bytes([size[0], size[1], size[2] & 0xf, 0]) as usize % (most + 1);
    let mut decoder = kraken::Decoder::default();
    let (made, first) = unpacked(&mut decoder, block, size, 0);
    let (again, second) = unpacked(&mut decoder, block, size, 0xa5);
    assert_eq!(made, again);
    if made.is_ok() {
        assert_eq!(made, Ok(size));
        assert!(first == second && size as u64 <= kraken::most(block.len() as u64));
    }
    made.is_ok()
}

fn unpacked(decoder: &mut kraken::Decoder, block: &[u8], size: usize, held: u8) -> (Result<usize, kraken::Corrupt>, Vec<u8>) {
    let mut out = vec![held; size + 64];
    let made = decoder.decode(block, &mut out[..size]);
    assert!(out[size..].iter().all(|&byte| byte == held), "written past the end");
    out.truncate(size);
    (made, out)
}

/// Runs the decoder of Oodle's codecs over a valid block. The input names a codec and spells matches and literals. The
/// block written from them must decode to what they say.
pub fn runs(input: &[u8]) -> bool {
    let Some((&[flags, scale, count], rest)) = input.split_first_chunk::<3>() else { return false };
    let Some((spelled, tail)) = rest.split_at_checked(usize::from(count) * 5) else { return false };
    let distances = if flags & 2 == 0 { Distances::Plain } else { Distances::Scaled(scale % 128 + 1) };
    let packed = |bytes: &[u8]| match flags >> 2 & 3 {
        0 => stream(0, bytes, 0),
        halves => coded(bytes, halves == 1),
    };
    let literals = |many: usize| tail.iter().copied().cycle().take(if tail.is_empty() { 0 } else { many }).collect::<Vec<u8>>();
    let spelled = spelled.as_chunks().0;
    let made = match flags >> 4 & 7 {
        way @ 0..6 if flags & 0x80 != 0 => {
            let (runs, taken) = spelled_runs(spelled, 7);
            Leviathan { before: vec![7; 8], literals: literals(taken + tail.len()), runs, written: Written::ALL[usize::from(way)], apart: flags & 1 != 0, distances }.made(&packed)
        }
        0 => {
            let (runs, taken) = spelled_runs(spelled, 3);
            let lz = Lz { before: vec![7; 8], literals: literals(taken + tail.len()), runs, delta: flags & 1 != 0, distances };
            lz.decoded().map(|want| (want, lz.packed(&packed)))
        }
        _ => {
            // With this flag the matches are in the block's second half, and one match fills the first.
            let second = flags & 0x80 != 0;
            let (steps, taken, size) = spelled_steps(spelled, if second { HALF } else { 0 });
            let halves = if second { [vec![Step::Near(8, HALF - 8)], steps] } else { [steps, Vec::new()] };
            let mermaid = Mermaid { before: vec![7; 8], literals: literals(taken + tail.len()), halves, size: size + tail.len(), delta: flags & 1 != 0 };
            (mermaid.size <= if second { 2 * HALF } else { HALF }).then(|| mermaid.decoded()).flatten().map(|want| (want, mermaid.packed(&packed, flags & 2 != 0)))
        }
    };
    let Some((want, block)) = made else { return false };
    if want.len() > MOST_LZ || block.len() >= want.len() {
        return false;
    }
    let (made, out) = unpacked(&mut kraken::Decoder::default(), &block, want.len(), 0xa5);
    assert_eq!(made, Ok(want.len()));
    assert!(out == want);
    true
}

fn long(byte: u8) -> usize {
    usize::from(byte).max(usize::from(byte).saturating_sub(200) * 97)
}

fn within(bytes: [u8; 3], made: usize) -> usize {
    8 + u32::from_le_bytes([bytes[0], bytes[1], bytes[2], 0]) as usize % (made - 7)
}

// `kept` is how many recent distances the codec remembers. The number of literals is returned too.
fn spelled_runs(spelled: &[[u8; 5]], kept: u8) -> (Vec<Run>, usize) {
    let (mut at, mut taken) = (8, 0);
    let runs = spelled.iter().map(|&[literals, matched, back @ ..]| {
        let (literals, matched) = (long(literals), long(matched) + 2);
        at += literals;
        let back = if back[0] < kept { Back::Recent(usize::from(back[0])) } else { Back::Stated(within(back, at) as u32) };
        (at, taken) = (at + matched, taken + literals);
        Run { literals, back, matched }
    });
    (runs.collect(), taken)
}

// Returns the commands, how many literals they take and where they end.
fn spelled_steps(spelled: &[[u8; 5]], begin: usize) -> (Vec<Step>, usize, usize) {
    let (mut at, mut taken) = (begin.max(8), 0);
    let steps = spelled.iter().map(|&[kind, many, back @ ..]| {
        let literals = usize::from(kind >> 5);
        let near = |made: usize| within(back, made.min(1 << 15)) as u16;
        let step = match kind & 7 {
            0 => Step::Literals(long(many) + 64),
            1 => Step::Near(near(at), long(many) + 91),
            // Nothing precedes the first half, so its far matches copy from the start of the block.
            2 => Step::Far(if begin == 0 { 0 } else { within(back, begin) as u32 }, long(many) + 8),
            3 => Step::Short(literals, None, usize::from(many & 0xf)),
            _ => Step::Short(literals, Some(near(at + literals)), 3 + usize::from(many) % 13),
        };
        let literals = match step {
            Step::Literals(n) | Step::Short(n, ..) => n,
            _ => 0,
        };
        (at, taken) = (at + literals + step.matched(), taken + literals);
        step
    });
    (steps.collect(), taken, at)
}

/// Runs the decoders of LZ4, Zlib, Gzip, Zstandard and LZMA. The input is one byte for the codec, 3 bytes for the decoded
/// size, then the block. A second run of the same decoder must give the same answer.
pub fn blocks(input: &[u8]) -> bool {
    let Some((&[codec, low, high, higher], block)) = input.split_first_chunk::<4>() else { return false };
    let codec = [Codec::Lz4, Codec::Zlib, Codec::Gzip, Codec::Zstd, Codec::Lzma][usize::from(codec % 5)];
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

/// Runs the decoder that undoes BC7Prep. The input is one byte by which every mode's count is shifted, 4 bytes of
/// flags, a byte for each mode's count, then the payload.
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

/// Runs the decoder of textures packed by Crunch over every level.
pub fn crunched(input: &[u8]) -> bool {
    let Ok(texture) = crunch::Texture::open(input) else { return false };
    let (mut first, mut second, mut read) = (Vec::new(), vec![0xa5; 64], true);
    for n in 0..texture.levels() {
        let decoded = texture.level(n, &mut first);
        assert_eq!(decoded, texture.level(n, &mut second));
        match decoded {
            Some(Ok(())) => assert!(first == second),
            _ => read = false,
        }
    }
    read
}
