// SPDX-FileCopyrightText: 2016 Powzix, for ooz
// SPDX-FileCopyrightText: the authors of oozextract
// SPDX-FileCopyrightText: 2026 stringwright, changed
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::entropy::{self, Head};
use crate::offsets::{self, Packed};
use crate::{check, Res};

#[derive(Clone, Copy)]
pub(crate) struct Stream {
    scratch: bool,
    start: usize,
    pub(crate) len: usize,
}

impl Stream {
    pub(crate) fn backing<'a>(&self, input: &'a [u8], scratch: &'a [u8]) -> &'a [u8] {
        &(if self.scratch { scratch } else { input })[self.start..]
    }

    fn bytes<'a>(&self, input: &'a [u8], scratch: &'a [u8]) -> &'a [u8] {
        &self.backing(input, scratch)[..self.len]
    }
}

pub(crate) struct Streams {
    pub(crate) literals: Stream,
    pub(crate) commands: Stream,
    pub(crate) delta: bool,
}

fn stream(input: &[u8], src: &mut usize, end: usize, scratch: &mut [u8], used: &mut usize, bound: usize) -> Res<Stream> {
    let head = Head::read(input, *src, end)?;
    check(head.size <= bound, "LZ stream's size")?;
    if head.stored() {
        let stream = Stream { scratch: false, start: *src + head.len, len: head.size };
        *src += head.len + head.src;
        return Ok(stream);
    }
    let rest = &mut scratch[*used..];
    check(head.size <= rest.len(), "LZ stream's size")?;
    let (out, nested) = rest.split_at_mut(head.size);
    let (n, made) = entropy::bytes(input, *src, end, out, nested, 0)?;
    let stream = Stream { scratch: true, start: *used, len: made };
    *used += made;
    *src += n;
    Ok(stream)
}

impl Streams {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn read(input: &[u8], mut src: usize, end: usize, window: &mut [u8], pos: usize, count: usize, mode: usize, scratch: &mut [u8], offs: &mut Vec<i32>, lens: &mut Vec<i32>) -> Res<Streams> {
        check(mode <= 1 && end - src >= 13, "LZ chunk")?;
        if pos == 0 {
            check(count >= 8, "LZ chunk")?;
            window[pos..pos + 8].copy_from_slice(&input[src..src + 8]);
            src += 8;
        }
        check(input.get(src).is_some_and(|&flag| flag & 0x80 == 0), "LZ chunk's flags")?;
        let mut used = 0;
        let literals = stream(input, &mut src, end, scratch, &mut used, count)?;
        let commands = stream(input, &mut src, end, scratch, &mut used, count)?;
        check(end - src >= 3, "LZ chunk")?;
        let (mut scale, mut extra) = (0, None);
        let offsets = if input[src] & 0x80 != 0 {
            scale = input[src] as i32 - 127;
            src += 1;
            let offsets = stream(input, &mut src, end, scratch, &mut used, commands.len)?;
            if scale != 1 {
                let more = stream(input, &mut src, end, scratch, &mut used, offsets.len)?;
                check(more.len == offsets.len, "LZ offsets")?;
                extra = Some(more);
            }
            offsets
        } else {
            stream(input, &mut src, end, scratch, &mut used, commands.len)?
        };
        let lengths = stream(input, &mut src, end, scratch, &mut used, count >> 2)?;
        let scratch = &*scratch;
        let packed = Packed {
            offsets: offsets.bytes(input, scratch),
            extra: extra.map(|e| e.bytes(input, scratch)),
            scale,
            lengths: lengths.bytes(input, scratch),
        };
        check(src <= end, "LZ chunk")?;
        offsets::unpack(input, src, end, &packed, offs, lens)?;
        Ok(Streams { literals, commands, delta: mode == 0 })
    }
}
