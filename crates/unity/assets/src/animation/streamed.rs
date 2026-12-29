// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::sync::atomic::{AtomicU64, Ordering};

use urtext_cursor::Refused;

type Word = [u8; 4];

// Curves as a run of frames, each a time, a count and that many keys. A key is the number of its curve and a cubic of the time
// since the frame, which holds until the curve's next key.
#[derive(Clone, Debug)]
pub(super) struct Streamed<'v> {
    // Tells it apart from every other. Its bytes cannot, as those of the next clip can lie at the same place.
    id: u64,
    words: &'v [Word],
    curves: usize,
}

const KEY: usize = 5;

// The key of each curve at a time.
#[derive(Clone, Debug, Default)]
pub(super) struct Cursor {
    of: Option<u64>,
    time: f32,
    next: usize,
    keys: Vec<Key>,
}

#[derive(Clone, Copy, Debug, Default)]
struct Key {
    from: f32,
    cubic: [f32; 4],
}

impl<'v> Streamed<'v> {
    pub(super) fn read(words: &'v [Word], curves: usize) -> Result<Streamed<'v>, Refused> {
        const REFUSED: Refused = Refused::Malformed("m_StreamedClip");
        static NEXT: AtomicU64 = AtomicU64::new(0);
        // The first frame is at the least time there is, but not at infinity.
        let (mut at, mut last) = (0, f32::MIN);
        while at < words.len() {
            let (time, keys) = frame(words, at).ok_or(REFUSED)?;
            let rises = time >= last;
            if !rises || keys.iter().any(|key| u32::from_le_bytes(key[0]) as usize >= curves) {
                return Err(REFUSED);
            }
            last = time;
            at += 2 + keys.len() * KEY;
        }
        Ok(Streamed { id: NEXT.fetch_add(1, Ordering::Relaxed), words, curves })
    }
}

fn frame(words: &[Word], at: usize) -> Option<(f32, &[[Word; KEY]])> {
    let &[time, count] = words.get(at..at + 2)? else { return None };
    let keys = words.get(at + 2..)?.get(..(u32::from_le_bytes(count) as usize).checked_mul(KEY)?)?;
    Some((f32::from_le_bytes(time), keys.as_chunks().0))
}

impl Cursor {
    // Appends the value of each curve. Going forward costs what lies between, and going back begins anew.
    pub(super) fn values(&mut self, clip: &Streamed, time: f32, out: &mut Vec<f32>) {
        if self.of != Some(clip.id) || time < self.time {
            (self.of, self.next) = (Some(clip.id), 0);
            self.keys.clear();
            self.keys.resize(clip.curves, Key::default());
        }
        self.time = time;
        while let Some((from, keys)) = frame(clip.words, self.next).filter(|(from, _)| *from <= time) {
            for [curve, cubic @ ..] in keys {
                self.keys[u32::from_le_bytes(*curve) as usize] = Key { from, cubic: cubic.map(f32::from_le_bytes) };
            }
            self.next += 2 + keys.len() * KEY;
        }
        out.extend(self.keys.iter().map(|&Key { from, cubic: [a, b, c, d] }| {
            let since = time - from;
            ((a * since + b) * since + c) * since + d
        }));
    }
}
