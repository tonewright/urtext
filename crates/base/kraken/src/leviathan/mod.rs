// SPDX-FileCopyrightText: 2016 Powzix, for ooz
// SPDX-FileCopyrightText: the authors of oozextract
// SPDX-FileCopyrightText: 2026 stringwright, changed
// SPDX-License-Identifier: GPL-3.0-or-later

use std::hint::select_unpredictable;

use crate::copies::{Window, NEAREST};
use crate::offsets::{Distances, STATED_FROM};
use crate::stream::{Reading, Stream, MOST_STREAMS};
use crate::{check, Chunk, Corrupt, Res, Room};
use literals::{Leading, Literals, Placed, Plain, Predicted};

mod literals;

const COMMAND_STREAMS: usize = 8;
const LITERAL_STREAMS: usize = MOST_STREAMS;
// The flags of a chunk whose commands lie in several streams.
const COMMANDS_APART: u8 = 0x83;
const RECENT: usize = 7;

pub(crate) fn chunk(chunk: &Chunk, window: &mut [u8], room: &mut Room) -> Res<()> {
    let &Chunk { input, pos, count, mode, .. } = chunk;
    check(mode <= 5 && chunk.end - chunk.src >= 13, "LZ chunk")?;
    let mut reading = Reading::new(input, chunk.src, chunk.end, &mut room.scratch);
    let begin = reading.begin(window, pos)?;
    let distances = Distances::read(&mut reading, count / 3)?;
    let lengths = reading.stream(count / 5)?;
    let mut literals = [Stream::default(); LITERAL_STREAMS];
    let split = [1, 1, 2, 4, LITERAL_STREAMS, LITERAL_STREAMS][mode];
    match split {
        1 => literals[0] = reading.stream(count)?,
        split => reading.streams(&mut literals[..split], count)?,
    }
    let mut commands = [Stream::default(); COMMAND_STREAMS];
    let apart = match reading.peek()? {
        0..0x80 => {
            commands[0] = reading.stream(count)?;
            1
        }
        COMMANDS_APART => {
            reading.take(1)?;
            reading.streams(&mut commands, count)?;
            COMMAND_STREAMS
        }
        _ => return Err(Corrupt("LZ chunk's flags")),
    };
    distances.unpack(&reading, lengths, &mut room.offsets, &mut room.lengths)?;

    let scratch = &room.scratch[..];
    let literals = literals.map(|stream| stream.bytes(input, scratch));
    let runs = Runs { commands: commands.map(|stream| stream.bytes(input, scratch)), apart, offsets: &room.offsets, lengths: &room.lengths, begin };
    let window = Window::new(window, pos + count)?;
    match mode {
        0 => runs.run(window, Plain::<true>(literals[0])),
        1 => runs.run(window, Plain::<false>(literals[0])),
        2 => runs.run(window, Leading { first: literals[1], rest: literals[0] }),
        3 => runs.run(window, Placed::<4>(literals)),
        4 => runs.run(window, Predicted(literals)),
        _ => runs.run(window, Placed::<16>(literals)),
    }
}

struct Runs<'a> {
    // If the commands are in several streams, each is in the one chosen by the position where its literals begin.
    commands: [&'a [u8]; COMMAND_STREAMS],
    apart: usize,
    offsets: &'a [i32],
    lengths: &'a [i32],
    begin: usize,
}

// `order` holds the indices in `offsets` of the last distances, four bits each and the latest first, so that none is
// moved.
struct Recent {
    offsets: [i32; RECENT + 1],
    order: u32,
}

impl Recent {
    // Returns the distance `which`, or `new` if `which` is `RECENT`, and makes it the latest.
    #[inline(always)]
    fn take(&mut self, which: usize, new: i32) -> i32 {
        let bits = 4 * (which as u32 & 7);
        let place = self.order >> bits & 7;
        let before = self.order & ((1 << bits) - 1);
        self.order = self.order & (u32::MAX << bits << 4) | before << 4 | place;
        let slot = &mut self.offsets[place as usize];
        *slot = select_unpredictable(which == RECENT, new, *slot);
        *slot
    }
}

impl Runs<'_> {
    fn run<L: Literals>(self, window: Window, literals: L) -> Res<()> {
        match self.apart {
            1 => self.commands::<L, false>(window, literals),
            _ => self.commands::<L, true>(window, literals),
        }
    }

    fn commands<L: Literals, const APART: bool>(self, mut window: Window, mut literals: L) -> Res<()> {
        let mut commands = self.commands;
        let (mut taken, mut lengths) = (0, self.lengths.iter());
        let mut d = self.begin;
        let mut recent = Recent { offsets: [-(NEAREST as i32); RECENT + 1], order: 0x7654_3210 };
        let mut last = NEAREST;
        let count = commands.iter().map(|stream| stream.len()).sum::<usize>();
        let mut alone = commands[0].iter();
        for _ in 0..count {
            let command = if APART {
                let stream = &mut commands[d % COMMAND_STREAMS];
                let (&command, rest) = stream.split_first().ok_or(Corrupt("LZ commands"))?;
                *stream = rest;
                command
            } else {
                *alone.next().ok_or(Corrupt("LZ commands"))?
            };
            let command = usize::from(command);
            let mut n = command >> 3 & 3;
            if n == 3 {
                // A run is never longer than a chunk, so the high byte is 0 unless the block is damaged.
                n = *lengths.next().ok_or(Corrupt("LZ lengths"))? as usize & 0xff_ffff;
            }
            literals.put(&mut window, d, n, last)?;
            d += n;
            let which = command >> 5;
            let offset = recent.take(which, self.offsets.get(taken).copied().unwrap_or(0));
            taken += usize::from(which == RECENT);
            last = (offset as u32).wrapping_neg() as usize;
            let mut n = (command & 7) + 2;
            if n == 9 {
                n = (*lengths.next_back().ok_or(Corrupt("LZ lengths"))? as u32 as usize) + (7 + 2 - STATED_FROM);
            }
            window.matched::<16>(d, last, n)?;
            d += n;
        }
        check(taken == self.offsets.len() && lengths.next().is_none(), "LZ commands")?;
        let left = window.end - d;
        literals.put(&mut window, d, left, last)?;
        check(literals.spent(), "LZ literals")
    }
}
