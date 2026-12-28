// SPDX-FileCopyrightText: 2016 Powzix, for ooz
// SPDX-FileCopyrightText: the authors of oozextract
// SPDX-FileCopyrightText: 2026 stringwright, changed
// SPDX-License-Identifier: GPL-3.0-or-later

use std::hint::select_unpredictable;

use crate::copies::{Window, NEAREST};
use crate::offsets::{Distances, STATED_FROM};
use crate::stream::Reading;
use crate::{check, Chunk, Corrupt, Res, Room};

struct Runs<'a> {
    commands: &'a [u8],
    literals: &'a [u8],
    offsets: &'a [i32],
    lengths: std::slice::Iter<'a, i32>,
}

pub(crate) fn chunk(chunk: &Chunk, window: &mut [u8], room: &mut Room) -> Res<()> {
    let &Chunk { input, pos, count, mode, .. } = chunk;
    check(mode <= 1 && chunk.end - chunk.src >= 13, "LZ chunk")?;
    let mut reading = Reading::new(input, chunk.src, chunk.end, &mut room.scratch);
    let begin = reading.begin(window, pos)?;
    check(reading.peek()? & 0x80 == 0, "LZ chunk's flags")?;
    let literals = reading.stream(count)?;
    let commands = reading.stream(count)?;
    check(reading.left() >= 3, "LZ chunk")?;
    let distances = Distances::read(&mut reading, commands.len)?;
    let lengths = reading.stream(count >> 2)?;
    distances.unpack(&reading, lengths, &mut room.offsets, &mut room.lengths)?;

    let scratch = &room.scratch[..];
    let runs = Runs { commands: commands.bytes(input, scratch), literals: literals.bytes(input, scratch), offsets: &room.offsets, lengths: room.lengths.iter() };
    let window = Window::new(window, pos + count)?;
    match mode {
        0 => runs.run::<true>(window, begin),
        _ => runs.run::<false>(window, begin),
    }
}

impl Runs<'_> {
    fn run<const DELTA: bool>(mut self, mut window: Window, mut d: usize) -> Res<()> {
        let mut recent = [-(NEAREST as i32); 3];
        let (mut last, mut taken) = (NEAREST, 0);
        for &command in self.commands {
            let mut n = usize::from(command & 3);
            if n == 3 {
                n = self.length()?;
            }
            window.literals::<DELTA>(d, &mut self.literals, n, last)?;
            d += n;
            let which = command >> 6;
            let new = self.offsets.get(taken).copied().unwrap_or(0);
            taken += usize::from(which == 3);
            let odd = which & 1 != 0;
            let low = select_unpredictable(odd, recent[1], recent[0]);
            let high = select_unpredictable(odd, new, recent[2]);
            let offset = select_unpredictable(which >= 2, high, low);
            let third = select_unpredictable(which >= 2, recent[1], recent[2]);
            let second = select_unpredictable(which >= 1, recent[0], recent[1]);
            recent = [offset, second, third];
            last = (offset as u32).wrapping_neg() as usize;
            let short = usize::from(command >> 2 & 0xf);
            let n = if short == 15 { self.length()? + (15 + 2 - STATED_FROM) } else { short + 2 };
            window.matched::<16>(d, last, n)?;
            d += n;
        }
        check(taken == self.offsets.len() && self.lengths.next().is_none(), "LZ commands")?;
        window.literals::<DELTA>(d, &mut self.literals, window.end - d, last)?;
        check(self.literals.is_empty(), "LZ literals")
    }

    #[inline(always)]
    fn length(&mut self) -> Res<usize> {
        Ok(*self.lengths.next().ok_or(Corrupt("LZ lengths"))? as u32 as usize)
    }
}
