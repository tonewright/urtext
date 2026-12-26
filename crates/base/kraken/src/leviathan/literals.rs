// SPDX-FileCopyrightText: 2016 Powzix, for ooz
// SPDX-FileCopyrightText: the authors of oozextract
// SPDX-FileCopyrightText: 2026 stringwright, changed
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::copies::Window;
use crate::{Corrupt, Res};

const SPENT: Corrupt = Corrupt("LZ literals");

// The ways in which a chunk stores its literals.
pub(super) trait Literals {
    // `last` is the distance of the match before these literals.
    fn put(&mut self, window: &mut Window, d: usize, n: usize, last: usize) -> Res<()>;

    fn spent(&self) -> bool;
}

fn next(stream: &mut &[u8]) -> Res<u8> {
    let (&literal, rest) = stream.split_first().ok_or(SPENT)?;
    *stream = rest;
    Ok(literal)
}

// One stream. With `DELTA`, each literal is added to the byte at the last match's distance.
pub(super) struct Plain<'a, const DELTA: bool>(pub(super) &'a [u8]);

impl<const DELTA: bool> Literals for Plain<'_, DELTA> {
    #[inline(always)]
    fn put(&mut self, window: &mut Window, d: usize, n: usize, last: usize) -> Res<()> {
        window.literals::<DELTA>(d, &mut self.0, n, last)
    }

    fn spent(&self) -> bool {
        self.0.is_empty()
    }
}

// The first literal after each match lies in a stream of its own.
pub(super) struct Leading<'a> {
    pub(super) first: &'a [u8],
    pub(super) rest: &'a [u8],
}

impl Literals for Leading<'_> {
    #[inline(always)]
    fn put(&mut self, window: &mut Window, d: usize, n: usize, last: usize) -> Res<()> {
        if n == 0 {
            return Ok(());
        }
        window.literals::<true>(d, &mut self.first, 1, last)?;
        window.literals::<true>(d + 1, &mut self.rest, n - 1, last)
    }

    fn spent(&self) -> bool {
        self.first.is_empty() && self.rest.is_empty()
    }
}

// `N` streams, chosen by the literal's position modulo `N`. A chunk begins at a multiple of `N`.
pub(super) struct Placed<'a, const N: usize>(pub(super) [&'a [u8]; 16]);

impl<const N: usize> Literals for Placed<'_, N> {
    #[inline(always)]
    fn put(&mut self, window: &mut Window, d: usize, n: usize, last: usize) -> Res<()> {
        window.each(d, n, last, |at, before| Ok(next(&mut self.0[at % N])?.wrapping_add(before)))
    }

    fn spent(&self) -> bool {
        self.0.iter().all(|stream| stream.is_empty())
    }
}

// Sixteen streams, chosen by the high four bits of the byte before the literal.
pub(super) struct Predicted<'a>(pub(super) [&'a [u8]; 16]);

impl Literals for Predicted<'_> {
    #[inline(always)]
    fn put(&mut self, window: &mut Window, d: usize, n: usize, _: usize) -> Res<()> {
        window.each(d, n, 1, |_, before| next(&mut self.0[usize::from(before >> 4)]))
    }

    fn spent(&self) -> bool {
        self.0.iter().all(|stream| stream.is_empty())
    }
}
