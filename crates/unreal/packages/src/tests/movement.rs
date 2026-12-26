// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::movement::{Movement, Packing};
use crate::packed::Packed;
use crate::Refused;
use urtext_cursor::Cursor;
use urtext_unreal_fixtures::W;

const REFUSED: Refused = Refused::Layout("a morph target's packed movement");

// A batch of so many vertices from `first` on, its bits from byte `from`, each number as wide as `widths` say: a vertex's, a
// movement's three and a normal's.
fn carded(from: u32, count: u32, first: u32, widths: [u32; 7], least: [i32; 6]) -> [u8; 40] {
    let [index, x, y, z, i, j, k] = widths;
    let mut w = W::default();
    w.u32(from).u32(index | x << 5 | y << 10 | z << 15 | 1 << 20 | count << 21).u32(first);
    least[..3].iter().for_each(|&least| _ = w.i32(least));
    w.u32(i | j << 5 | k << 10);
    least[3..].iter().for_each(|&least| _ = w.i32(least));
    w.0.try_into().expect("ten words")
}

#[test]
fn a_batch_of_any_widths_reads_as_its_bits_do_one_by_one() {
    let mut state = 0x9e37_79b9_7f4a_7c15u64;
    let mut random = |below: u32| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state >> 32) as u32 % below
    };
    for wide in [8, 32].into_iter().cycle().take(400) {
        let mut widths: [u32; 7] = std::array::from_fn(|_| random(wide));
        widths[0] %= 12;
        let least = std::array::from_fn(|_| random(1 << 20) as i32 - (1 << 19));
        let (count, first, from) = (1 + random(64), random(100), 4 * random(3));
        let words: Vec<u8> = (0..(from + (count * widths.iter().sum::<u32>()).div_ceil(32) * 4)).map(|_| random(256) as u8).collect();
        let mut at = from as usize * 8;
        let mut next = |width: u32| {
            let value = (0..width as usize).fold(0u32, |value, bit| value | u32::from(words[(at + bit) / 8] >> ((at + bit) % 8) & 1) << bit);
            at += width as usize;
            value
        };
        let want: Vec<_> = (0..count).map(|n| {
            let vertex = first + n + next(widths[0]);
            let numbers: [f32; 6] = std::array::from_fn(|k| least[k].wrapping_add(next(widths[k + 1]) as i32) as f32 * if k < 3 { 0.25 } else { 0.5 });
            (vertex, numbers)
        }).collect();
        let most = want.iter().map(|held| held.0).max().expect("one or more");
        let batches = [carded(from, count, first, widths, least)];
        let read = Movement::carded(&batches, &words, [0.25, 0.5], most + 1).expect("reads");
        let got: Vec<_> = read.iter().map(|moved| (moved.vertex, [moved.by, moved.normal].concat().try_into().expect("six"))).collect();
        assert_eq!(got, want, "{widths:?}");
        assert_eq!(Movement::carded(&batches, &words, [0.25, 0.5], most), Err(REFUSED), "a vertex past the level's");
    }
}

#[test]
fn a_batch_longer_than_any_engine_makes_or_past_its_words_is_refused() {
    let still = |count| Movement::carded(&[carded(0, count, 0, [0; 7], [0; 6])], &[], [1.0; 2], 1_000).map(|read| read.len());
    assert_eq!([still(64), still(65)], [Ok(64), Err(REFUSED)]);
    let held = |from| Movement::carded(&[carded(from, 8, 0, [0, 4, 0, 0, 0, 0, 0], [0; 6])], &[0; 8], [1.0; 2], 1_000).map(|read| read.len());
    assert_eq!([held(4), held(5), held(u32::MAX)], [Ok(8), Err(REFUSED), Err(REFUSED)]);
    let own = |width, turned| {
        let mut w = W::default();
        w.u32(1).u32(0).u32(1).u32(turned).u8(0).u8(width).zeros(5 + 4 + 24).u32(1).u32(0).f32(1.0).f32(1.0);
        Packing::read(&mut Cursor::new(&w.0)).and_then(|own| own.movement(1_000)).map(|read| read.map(|read| read.len()))
    };
    assert_eq!([own(31, 1), own(32, 1), own(31, 2)], [Ok(Some(1)), Err(REFUSED), Err(REFUSED)]);
}

#[test]
fn a_levels_packed_targets_are_as_many_in_each_of_its_lists_and_share_no_batch() {
    let read = |bounds: [u32; 2], first: &[u32], count: &[u32]| {
        let mut w = W::default();
        // Three batches, of which the level says it has two.
        w.u32(30).0.extend([1, 2, 0].map(|count| carded(120, count, 0, [0; 7], [0; 6])).concat());
        bounds.iter().for_each(|&bound| _ = w.u32(bound).zeros(16 * bound as usize));
        for list in [first, count] {
            w.u32(list.len() as u32);
            list.iter().for_each(|&n| _ = w.u32(n));
        }
        w.u32(2).f32(1.0).f32(1.0);
        let packed = Packed::read(&mut Cursor::new(&w.0), 2)?;
        Ok([packed.movement(0, 9)?.len(), packed.movement(1, 9)?.len()])
    };
    assert_eq!([read([2, 2], &[0, 1], &[1, 1]), read([2, 2], &[1 << 20, 0], &[0, 2])], [Ok([1, 2]), Ok([0, 3])]);
    for (bounds, first, count) in [([1, 2], [0, 1], [1, 1]), ([2, 1], [0, 1], [1, 1]), ([2, 2], [0, 0], [1, 1]), ([2, 2], [0, 1], [2, 1]), ([2, 2], [0, 1], [1, 2])] {
        assert_eq!(read(bounds, &first, &count), Err(REFUSED), "{bounds:?} {first:?} {count:?}");
    }
    assert_eq!(read([2, 2], &[0], &[1]), Err(REFUSED));
}
