// SPDX-FileCopyrightText: 2016 Powzix, for ooz
// SPDX-FileCopyrightText: the authors of oozextract
// SPDX-FileCopyrightText: 2026 stringwright, changed
// SPDX-License-Identifier: GPL-3.0-or-later

use std::hint::select_unpredictable;

use crate::copies::{Window, NEAREST};
use crate::fetch::le16;
use crate::stream::Reading;
use crate::{check, Chunk, Corrupt, Res, Room};

// A chunk is decoded in two halves of 64 KB, each with its own commands and its own far matches.
const HALF: usize = 0x10000;
const PACKED: usize = 0xffff;
const MANY: usize = 0xfff;
// A far distance of this or more takes a fourth byte.
const FARTHER: u32 = 0xc0_0000;

// The input of one half's commands. The second half goes on where the first ended.
struct Runs<'a> {
    literals: &'a [u8],
    near: &'a [[u8; 2]],
    lengths: &'a [u8],
    last: usize,
}

pub(crate) fn chunk(chunk: &Chunk, window: &mut [u8], room: &mut Room) -> Res<()> {
    let &Chunk { input, pos, count, mode, .. } = chunk;
    check(mode <= 1 && chunk.end - chunk.src >= 10, "LZ chunk")?;
    let mut reading = Reading::new(input, chunk.src, chunk.end, &mut room.scratch);
    let begin = reading.begin(window, pos)?;
    let literals = reading.stream(count)?;
    let commands = reading.stream(count)?;
    let split = if count > HALF { short(&mut reading)? } else { commands.len };
    check(split <= commands.len, "LZ commands")?;
    let stated = short(&mut reading)?;
    let near = match stated {
        PACKED => {
            let (high, low) = (reading.stream(count >> 1)?, reading.stream(count >> 1)?);
            check(high.len == low.len, "LZ offsets")?;
            let (high, low) = (high.bytes(input, reading.scratch), low.bytes(input, reading.scratch));
            room.near.clear();
            room.near.extend(low.iter().zip(high).map(|(&low, &high)| [low, high]));
            &room.near[..]
        }
        stated => reading.take(2 * stated)?.as_chunks().0,
    };
    let packed = le24(reading.take(3)?);
    let (mut first, mut second) = (packed as usize >> 12, packed as usize & MANY);
    for many in [&mut first, &mut second] {
        if *many == MANY {
            *many = short(&mut reading)?;
        }
    }
    room.far.clear();
    far(&mut reading, first, &mut room.far)?;
    far(&mut reading, second, &mut room.far)?;

    let lengths = reading.take(reading.left())?;
    let mut runs = Runs { literals: literals.bytes(input, &room.scratch), near, lengths, last: NEAREST };
    let (commands, (first, second)) = (commands.bytes(input, &room.scratch).split_at(split), room.far.split_at(first));
    let (middle, end) = (pos + count.min(HALF), pos + count);
    if mode == 0 {
        runs.half::<true>(Window::new(window, middle)?, commands.0, first, pos, begin, middle)?;
        runs.half::<true>(Window::new(window, end)?, commands.1, second, middle, middle, end)?;
    } else {
        runs.half::<false>(Window::new(window, middle)?, commands.0, first, pos, begin, middle)?;
        runs.half::<false>(Window::new(window, end)?, commands.1, second, middle, middle, end)?;
    }
    check(runs.literals.is_empty() && runs.near.is_empty() && runs.lengths.is_empty(), "LZ commands")
}

fn short(reading: &mut Reading) -> Res<usize> {
    Ok(le16(reading.take(2)?, 0) as usize)
}

fn le24(bytes: &[u8]) -> u32 {
    u32::from_le_bytes([bytes[0], bytes[1], bytes[2], 0])
}

// A far distance is counted back from the start of its half.
fn far(reading: &mut Reading, count: usize, into: &mut Vec<u32>) -> Res<()> {
    check(count <= reading.left() / 3, "LZ offsets")?;
    for _ in 0..count {
        let mut back = le24(reading.take(3)?);
        if back >= FARTHER {
            back += u32::from(reading.take(1)?[0]) << 22;
        }
        into.push(back);
    }
    Ok(())
}

// The first command of a short match. Commands 3 to 23 are far matches of 8 to 28 bytes.
const SHORT: usize = 24;
// The least lengths of long literals, near matches and far matches. What is stated is added to them.
const LEAST_LITERALS: usize = 64;
const LEAST_NEAR: usize = 91;
const LEAST_FAR: usize = 29;

impl Runs<'_> {
    fn half<const DELTA: bool>(&mut self, mut window: Window, commands: &[u8], far: &[u32], begin: usize, mut d: usize, end: usize) -> Res<()> {
        let mut far = far.iter();
        let (mut literals, mut near, mut last) = (self.literals, self.near, self.last);
        for &command in commands {
            let command = usize::from(command);
            if command >= SHORT {
                let (n, matched) = (command & 7, command >> 3 & 0xf);
                // Whether a match repeats the last distance is as good as random, so nothing branches on it.
                let new = command & 0x80 == 0;
                let back = select_unpredictable(new, near.first().map_or(0, |&back| u16::from_le_bytes(back).into()), last);
                near = near.get(usize::from(new)..).ok_or(Corrupt("LZ offsets"))?;
                window.both::<DELTA>(d, &mut literals, n, last, back, matched)?;
                last = back;
                d += n + matched;
            } else if command > 2 {
                last = (d - begin) + *far.next().ok_or(Corrupt("LZ offsets"))? as usize;
                window.matched::<32>(d, last, command + 5)?;
                d += command + 5;
            } else if command == 0 {
                let n = self.length()? + LEAST_LITERALS;
                window.literals::<DELTA>(d, &mut literals, n, last)?;
                d += n;
            } else {
                let n;
                (last, n) = if command == 1 {
                    (near.split_off_first().map(|&back| u16::from_le_bytes(back).into()).ok_or(Corrupt("LZ offsets"))?, self.length()? + LEAST_NEAR)
                } else {
                    ((d - begin) + *far.next().ok_or(Corrupt("LZ offsets"))? as usize, self.length()? + LEAST_FAR)
                };
                window.matched::<32>(d, last, n)?;
                d += n;
            }
        }
        check(far.next().is_none() && d <= end, "LZ commands")?;
        window.literals::<DELTA>(d, &mut literals, end - d, last)?;
        (self.literals, self.near, self.last) = (literals, near, last);
        Ok(())
    }

    fn length(&mut self) -> Res<usize> {
        let (&first, rest) = self.lengths.split_first().ok_or(Corrupt("LZ lengths"))?;
        self.lengths = rest;
        if first <= 251 {
            return Ok(first.into());
        }
        let (more, rest) = rest.split_first_chunk().ok_or(Corrupt("LZ lengths"))?;
        self.lengths = rest;
        Ok(usize::from(first) + 4 * usize::from(u16::from_le_bytes(*more)))
    }
}
