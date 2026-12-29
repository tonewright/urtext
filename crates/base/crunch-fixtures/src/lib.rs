// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Packs textures as Crunch does, in the form that Unity gave it, to test the `crunch` crate. The files are valid, but far
//! larger than what a real encoder would write.

mod codes;

use codes::Codes;

pub use codes::Bits;

/// A texture to pack.
#[derive(Clone, Debug)]
pub struct Packed {
    /// The width of the first level in pixels.
    pub width: u16,
    /// The height of the first level in pixels.
    pub height: u16,
    /// Whether its blocks are BC3, and not BC1.
    pub alpha: bool,
    /// The blocks of each level, the first row first.
    pub levels: Vec<Vec<u8>>,
    /// Whether the codes of the first symbols have every length from 1 to 16.
    pub skewed: bool,
}

// The distinct endpoints and selectors of one half of the blocks.
#[derive(Default)]
struct Palette {
    endpoints: Vec<u64>,
    selectors: Vec<u64>,
}

impl Palette {
    fn place(all: &mut Vec<u64>, value: u64) -> usize {
        all.iter().position(|&held| held == value).unwrap_or_else(|| {
            all.push(value);
            all.len() - 1
        })
    }
}

// The entries of a block for each channel, the colour first, and where its endpoints are from.
#[derive(Clone, Default)]
struct Coded {
    source: usize,
    steps: Vec<usize>,
    selectors: Vec<usize>,
}

impl Packed {
    /// Returns a texture of `levels` levels, whose blocks differ but repeat some of the endpoints around them.
    pub fn patterned(width: u16, height: u16, alpha: bool, levels: u32) -> Packed {
        let across = |pixels: u16, level: u32| usize::from((pixels >> level).max(1)).div_ceil(4);
        let level = |level| {
            let (wide, high) = (across(width, level), across(height, level));
            (0..wide * high).flat_map(|n| {
                let (x, y) = ((n % wide) as u64, (n / wide) as u64);
                // Runs along a row, and columns that repeat what is above.
                let ends = if x % 5 < 2 { x } else { (x / 3 + y * 7) % 23 };
                let word = |seed: u64| ((ends * 0x0b51_3579) ^ seed) & 0xffff_ffff | ((x ^ (y * 3) ^ seed) % 19 * 0x0dd0_1234_5678) << 32;
                let half = |seed: u64| ((ends * 0x2f35) ^ seed) & 0xffff | (((x * 5) ^ y ^ seed) % 17 * 0x0135_7924_6801) << 16;
                let words = if alpha { vec![half(3 + u64::from(level)), word(1)] } else { vec![word(u64::from(level))] };
                words.into_iter().flat_map(u64::to_le_bytes)
            }).collect()
        };
        Packed { width, height, alpha, levels: (0..levels).map(level).collect(), skewed: false }
    }

    /// Returns the packed texture.
    pub fn bytes(&self) -> Vec<u8> {
        let channels = 1 + usize::from(self.alpha);
        let mut palettes: Vec<Palette> = (0..channels).map(|_| Palette::default()).collect();
        let entries: Vec<Vec<Vec<(usize, usize)>>> = self.levels.iter().map(|level| level.chunks(8 * channels).map(|block| {
            block.chunks(8).rev().zip(&mut palettes).enumerate().map(|(channel, (word, palette))| {
                let (word, ends) = (u64::from_le_bytes(word.try_into().expect("is whole")), if channel == 0 { 32 } else { 16 });
                (Palette::place(&mut palette.endpoints, word & ((1 << ends) - 1)), Palette::place(&mut palette.selectors, word >> ends))
            }).collect()
        }).collect()).collect();

        let mut tables = Bits::default();
        let sources = Codes::of(256, false);
        sources.store(&mut tables);
        let codes: Vec<_> = palettes.iter().map(|palette| [Codes::of(palette.endpoints.len(), self.skewed), Codes::of(palette.selectors.len(), self.skewed)]).collect();
        codes.iter().flatten().for_each(|codes| codes.store(&mut tables));
        let mut parts = vec![(tables.bytes(), 0)];
        for (channel, palette) in palettes.iter().enumerate() {
            parts.push((endpoints(channel, &palette.endpoints, self.skewed), palette.endpoints.len()));
            parts.push((selectors(channel, &palette.selectors, self.skewed), palette.selectors.len()));
        }
        let levels: Vec<_> = entries.iter().enumerate().map(|(n, blocks)| {
            let across = |pixels: u16| usize::from((pixels >> n).max(1)).div_ceil(4);
            level(blocks, across(self.width), across(self.height), &palettes, &sources, &codes)
        }).collect();
        self.file(&parts, &levels)
    }

    fn file(&self, parts: &[(Vec<u8>, usize)], levels: &[Vec<u8>]) -> Vec<u8> {
        let head = 70 + 4 * levels.len();
        let mut out = vec![0; head];
        let mut places = Vec::new();
        for (bytes, _) in parts {
            places.push(out.len());
            out.extend(bytes);
        }
        for (n, level) in levels.iter().enumerate() {
            let at = out.len() as u32;
            out[70 + 4 * n..][..4].copy_from_slice(&at.to_be_bytes());
            out.extend(level);
        }
        let size = out.len() as u32;
        let mut put = |at: usize, len: usize, number: usize| out[at..at + len].copy_from_slice(&number.to_be_bytes()[8 - len..]);
        put(0, 2, 0x4878);
        put(2, 2, head);
        put(6, 4, size as usize);
        put(12, 2, self.width.into());
        put(14, 2, self.height.into());
        put(16, 1, levels.len());
        put(17, 1, 1);
        put(18, 1, if self.alpha { 2 } else { 0 });
        put(65, 2, parts[0].0.len());
        put(67, 3, places[0]);
        for (n, (part, place)) in parts.iter().zip(&places).skip(1).enumerate() {
            put(33 + 8 * n, 3, *place);
            put(36 + 8 * n, 3, part.0.len());
            put(39 + 8 * n, 2, part.1);
        }
        out
    }
}

fn endpoints(channel: usize, all: &[u64], skewed: bool) -> Vec<u8> {
    let mut bits = Bits::default();
    // The place, the number of bits and the table of each number.
    let (tables, fields): (Vec<Codes>, &[(u32, u32, usize)]) = if channel == 0 {
        (vec![Codes::of(32, skewed), Codes::of(64, skewed)], &[(11, 5, 0), (5, 6, 1), (0, 5, 0), (27, 5, 0), (21, 6, 1), (16, 5, 0)])
    } else {
        (vec![Codes::of(256, skewed)], &[(0, 8, 0), (8, 8, 0)])
    };
    tables.iter().for_each(|table| table.store(&mut bits));
    let mut last = 0;
    for &entry in all {
        for &(place, wide, table) in fields {
            let step = (entry >> place).wrapping_sub(last >> place) & ((1 << wide) - 1);
            tables[table].put(step as usize, &mut bits);
        }
        last = entry;
    }
    bits.bytes()
}

fn selectors(channel: usize, all: &[u64], skewed: bool) -> Vec<u8> {
    // The step along the line between the endpoints, for each number that a block can hold.
    let (wide, steps): (u32, &[u64]) = if channel == 0 { (2, &[0, 3, 1, 2]) } else { (3, &[0, 7, 1, 2, 3, 4, 5, 6]) };
    let (mut bits, codes, mut last) = (Bits::default(), Codes::of(1 << (2 * wide), skewed), 0);
    codes.store(&mut bits);
    for &entry in all {
        let line: u64 = (0..16).map(|pixel| steps[(entry >> (pixel * wide) & ((1 << wide) - 1)) as usize] << (pixel * wide)).sum();
        (0..8).for_each(|pair| codes.put(((line ^ last) >> (2 * wide * pair) & ((1 << (2 * wide)) - 1)) as usize, &mut bits));
        last = line;
    }
    bits.bytes()
}

fn level(blocks: &[Vec<(usize, usize)>], wide: usize, high: usize, palettes: &[Palette], sources: &Codes, codes: &[[Codes; 2]]) -> Vec<u8> {
    let (columns, rows) = (wide.next_multiple_of(2), high.next_multiple_of(2));
    let (mut last, mut above, mut coded) = (vec![0; palettes.len()], vec![vec![0; palettes.len()]; columns], Vec::new());
    for n in 0..columns * rows {
        let (x, y) = (n % columns, n / columns);
        // What fills up a group is as the block before it.
        let (ends, selectors): (Vec<_>, Vec<_>) = match blocks.get(y * wide + x).filter(|_| x < wide) {
            Some(block) => block.iter().copied().unzip(),
            None => (last.clone(), vec![0; palettes.len()]),
        };
        let source = if ends == last { 1 } else if ends == above[x] { 2 + n % 2 } else { 0 };
        let steps = ends.iter().zip(&last).zip(palettes).map(|((&to, &from), palette)| (to + palette.endpoints.len() - from) % palette.endpoints.len()).collect();
        coded.push(Coded { source, steps, selectors });
        (above[x], last) = (ends.clone(), ends);
    }
    let mut bits = Bits::default();
    for (n, block) in coded.iter().enumerate() {
        let (x, y) = (n % columns, n / columns);
        if x % 2 == 0 && y % 2 == 0 {
            let group = [n, n + columns, n + 1, n + columns + 1].iter().rev().fold(0, |group, &n| group << 2 | coded[n].source);
            sources.put(group, &mut bits);
        }
        if block.source == 0 {
            block.steps.iter().zip(codes).for_each(|(&step, codes)| codes[0].put(step, &mut bits));
        }
        block.selectors.iter().zip(codes).for_each(|(&selector, codes)| codes[1].put(selector, &mut bits));
    }
    bits.bytes()
}
