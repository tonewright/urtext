// SPDX-FileCopyrightText: 2016 Powzix, for ooz
// SPDX-FileCopyrightText: the authors of oozextract
// SPDX-FileCopyrightText: 2026 stringwright, changed
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::copies::NEAREST;
use crate::entropy::{self, Head};
use crate::{check, Res};

#[derive(Clone, Copy, Default)]
pub(crate) struct Stream {
    scratch: bool,
    start: usize,
    pub(crate) len: usize,
}

impl Stream {
    pub(crate) fn bytes<'a>(&self, input: &'a [u8], scratch: &'a [u8]) -> &'a [u8] {
        &(if self.scratch { scratch } else { input })[self.start..][..self.len]
    }
}

// The streams of a chunk one after another, each left in the input where it is stored and unpacked into `scratch` where not.
pub(crate) struct Reading<'a, 's> {
    pub(crate) input: &'a [u8],
    pub(crate) src: usize,
    pub(crate) end: usize,
    pub(crate) scratch: &'s mut [u8],
    used: usize,
}

impl<'a, 's> Reading<'a, 's> {
    pub(crate) fn new(input: &'a [u8], src: usize, end: usize, scratch: &'s mut [u8]) -> Self {
        Reading { input, src, end, scratch, used: 0 }
    }

    // Where in `window` the chunk at `pos` goes on. A window opens with eight bytes as they are, so that a match has
    // something to lie in.
    pub(crate) fn begin(&mut self, window: &mut [u8], pos: usize) -> Res<usize> {
        if pos > 0 {
            return Ok(pos);
        }
        window[..NEAREST].copy_from_slice(self.take(NEAREST)?);
        Ok(NEAREST)
    }

    pub(crate) fn left(&self) -> usize {
        self.end - self.src
    }

    pub(crate) fn take(&mut self, n: usize) -> Res<&'a [u8]> {
        check(n <= self.left(), "LZ chunk")?;
        let taken = &self.input[self.src..self.src + n];
        self.src += n;
        Ok(taken)
    }

    pub(crate) fn peek(&self) -> Res<u8> {
        check(self.left() > 0, "LZ chunk")?;
        Ok(self.input[self.src])
    }

    pub(crate) fn stream(&mut self, bound: usize) -> Res<Stream> {
        let head = Head::read(self.input, self.src, self.end)?;
        check(head.size <= bound, "LZ stream's size")?;
        if head.stored() {
            let stream = Stream { scratch: false, start: self.src + head.len, len: head.size };
            self.src += head.len + head.src;
            return Ok(stream);
        }
        let rest = &mut self.scratch[self.used..];
        check(head.size <= rest.len(), "LZ stream's size")?;
        let (out, nested) = rest.split_at_mut(head.size);
        let (n, made) = entropy::bytes(self.input, self.src, self.end, out, nested, 0)?;
        let stream = Stream { scratch: true, start: self.used, len: made };
        self.used += made;
        self.src += n;
        Ok(stream)
    }

    // As many streams as `into` holds, gathered from interleaved ones, together no longer than `bound`.
    pub(crate) fn streams(&mut self, into: &mut [Stream], bound: usize) -> Res<()> {
        let rest = &mut self.scratch[self.used..];
        let (out, nested) = rest.split_at_mut(bound.min(rest.len()));
        let mut lens = [0; 16];
        let lens = &mut lens[..into.len()];
        self.src += entropy::arrays(self.input, self.src, self.end, out, lens, nested, 0)?;
        for (stream, &mut len) in into.iter_mut().zip(lens) {
            *stream = Stream { scratch: true, start: self.used, len };
            self.used += len;
        }
        Ok(())
    }
}
