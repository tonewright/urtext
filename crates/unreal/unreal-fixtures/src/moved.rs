// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::W;

/// A vertex, how far a fixture morph target moves it and how far it turns its normal, each number a multiple of a quarter.
pub type FiveMoved = (u32, [f32; 3], [f32; 3]);

const STEPS: [f32; 2] = [0.25, 0.125];
// So few that a target of a few vertices takes several.
const IN_BATCH: usize = 2;

#[derive(Default)]
struct Bits(Vec<bool>);

impl Bits {
    fn put(&mut self, value: u32, width: u32) {
        (0..width).for_each(|bit| self.0.push(value >> bit & 1 != 0));
    }

    fn fill(&mut self) {
        self.0.resize(self.0.len().next_multiple_of(32), false);
    }

    fn bytes(&self) -> Vec<u8> {
        self.0.chunks(8).map(|bits| bits.iter().rev().fold(0, |byte, &bit| byte << 1 | u8::from(bit))).collect()
    }
}

struct Batch {
    count: u32,
    turned: bool,
    first: u32,
    index: u32,
    widths: [u32; 6],
    least: [i32; 6],
    from: usize,
}

fn width(most: u32) -> u32 {
    u32::BITS - most.leading_zeros()
}

fn batch(moved: &[FiveMoved], bits: &mut Bits) -> Batch {
    let first = moved.iter().zip(0..).map(|(held, n)| held.0 - n).min().unwrap_or(0);
    let gaps: Vec<u32> = moved.iter().zip(0..).map(|(held, n)| held.0 - n - first).collect();
    let steps: Vec<[i32; 6]> = moved.iter().map(|held| std::array::from_fn(|k| if k < 3 { (held.1[k] / STEPS[0]) as i32 } else { (held.2[k - 3] / STEPS[1]) as i32 })).collect();
    let least: [i32; 6] = std::array::from_fn(|k| steps.iter().map(|held| held[k]).min().unwrap_or(0));
    let widths = std::array::from_fn(|k| steps.iter().map(|held| width((held[k] - least[k]) as u32)).max().unwrap_or(0));
    let made = Batch { count: moved.len() as u32, turned: moved.iter().any(|held| held.2 != [0.0; 3]), first, index: gaps.iter().map(|&gap| width(gap)).max().unwrap_or(0), widths, least, from: bits.0.len() };
    for (gap, held) in gaps.into_iter().zip(&steps) {
        bits.put(gap, made.index);
        (0..if made.turned { 6 } else { 3 }).for_each(|k| bits.put((held[k] - least[k]) as u32, widths[k]));
    }
    made
}

/// How far each of a level's `targets` moves its vertices, as the engine packs it for the graphics card.
pub(crate) fn on_card(w: &mut W, targets: &[&[FiveMoved]]) {
    let mut bits = Bits::default();
    let batches: Vec<Vec<Batch>> = targets.iter().map(|moved| moved.chunks(IN_BATCH).map(|moved| {
        let made = batch(moved, &mut bits);
        bits.fill();
        made
    }).collect()).collect();
    let total: usize = batches.iter().map(Vec::len).sum();
    let mut words = W::default();
    for made in batches.iter().flatten() {
        let widths = |from: usize| made.widths[from] | made.widths[from + 1] << 5 | made.widths[from + 2] << 10;
        words.u32((total * 40 + made.from / 8) as u32).u32(made.index | widths(0) << 5 | u32::from(made.turned) << 20 | made.count << 21).u32(made.first);
        made.least[..3].iter().for_each(|&least| _ = words.i32(least));
        words.u32(widths(3));
        made.least[3..].iter().for_each(|&least| _ = words.i32(least));
    }
    words.0.extend(bits.bytes());
    w.u32(words.0.len() as u32 / 4).0.extend(words.0);
    for _ in 0..2 {
        w.u32(targets.len() as u32).zeros(16 * targets.len());
    }
    w.u32(targets.len() as u32);
    let mut first = 0;
    for made in &batches {
        w.u32(first);
        first += made.len() as u32;
    }
    w.u32(targets.len() as u32);
    batches.iter().for_each(|made| _ = w.u32(made.len() as u32));
    w.u32(total as u32).f32(STEPS[0]).f32(STEPS[1]);
}

/// How far a target moves a level's vertices, as it packs that itself: each batch after the bits of the one before where
/// `close`, and from a word of its own otherwise; each says where its bits begin in units of `unit` bits.
pub(crate) fn in_target(w: &mut W, moved: &[FiveMoved], close: bool, unit: usize) {
    let mut bits = Bits::default();
    let batches: Vec<Batch> = moved.chunks(IN_BATCH).map(|moved| {
        if !close {
            bits.fill();
        }
        batch(moved, &mut bits)
    }).collect();
    bits.fill();
    w.u32(batches.len() as u32);
    for made in &batches {
        w.u32((made.from / unit) as u32).u32(made.count).u32(made.turned.into()).u8(made.index as u8);
        made.widths.iter().for_each(|&width| _ = w.u8(width as u8));
        w.u32(made.first);
        made.least.iter().for_each(|&least| _ = w.i32(least));
    }
    w.u32(bits.0.len() as u32 / 32).0.extend(bits.bytes());
    w.f32(STEPS[0]).f32(STEPS[1]);
}
