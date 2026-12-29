// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use urtext_cursor::{partition, Refused};
use urtext_trees::{Reference, Struct, Value};

use crate::fields::Needs;

const REFUSED: Refused = Refused::Malformed("an animation's keys");
pub(super) const BACK_AND_FORTH: Refused = Refused::unsupported("an animation that goes back and forth");

// A curve as its author made it: a value and two slopes for each of its numbers at each key.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Keyed<'v> {
    Numbers { keys: Keys<'v>, repeats: [bool; 2] },
    // Each time with an index in the clip's objects.
    Objects(Vec<(f32, u32)>),
}

// Each key is a time, and `width` numbers for its value, its slope on the left and its slope on the right. From Unity 2018 on,
// it goes on with a mode and `width` numbers for each of the two weights.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Keys<'v> {
    words: &'v [[u8; 4]],
    // The words of a key.
    stride: usize,
    len: usize,
    width: usize,
    weighted: bool,
}

#[derive(Clone, Copy)]
struct Side {
    time: f32,
    value: f32,
    slope: f32,
    // A third unless the key states another.
    weight: f32,
}

impl<'v> Keyed<'v> {
    // Reads an `AnimationCurve` with `width` numbers. Returns `None` if it has no key.
    pub(super) fn read(curve: &Struct<'v>, width: usize) -> Result<Option<Keyed<'v>>, Refused> {
        const FIELDS: [&str; 7] = ["time", "value", "inSlope", "outSlope", "weightedMode", "inWeight", "outWeight"];
        let held = curve.array("m_Curve")?;
        let Some(Value::Struct(first)) = held.iter().next() else { return if held.is_empty() { Ok(None) } else { Err(REFUSED) } };
        let named = first.fields().map(|(name, _)| name);
        let weighted = first.fields().count() == FIELDS.len();
        let fields = if weighted { &FIELDS[..] } else { &FIELDS[..4] };
        let stride = 1 + 3 * width + if weighted { 1 + 2 * width } else { 0 };
        let keys = Keys { words: held.packed().ok_or(REFUSED)?.as_chunks().0, stride, len: held.len(), width, weighted };
        if !named.eq(fields.iter().copied()) || Some(keys.words.len()) != keys.len.checked_mul(stride) {
            return Err(REFUSED);
        }
        let rises = (0..keys.len).map(|n| keys.time(n)).try_fold(f32::NEG_INFINITY, |last, time| (time.is_finite() && time >= last).then_some(time));
        rises.ok_or(REFUSED)?;
        // A single key has nothing to repeat, whatever it says.
        let repeats = if keys.len == 1 { [false; 2] } else { [outside(curve, "m_PreInfinity")?, outside(curve, "m_PostInfinity")?] };
        Ok(Some(Keyed::Numbers { keys, repeats }))
    }

    // Reads the keys of a `PPtrCurve`, and adds what they refer to to `objects`.
    pub(super) fn objects(curve: &Struct<'v>, objects: &mut Vec<Option<Reference>>) -> Result<Option<Keyed<'v>>, Refused> {
        let mut keys = Vec::new();
        for key in curve.parts("curve")? {
            let key = key?;
            let time = key.float("time")?;
            if !time.is_finite() || keys.last().is_some_and(|&(last, _)| last > time) {
                return Err(REFUSED);
            }
            keys.push((time, objects.len() as u32));
            objects.push(key.reference("value")?);
        }
        Ok((!keys.is_empty()).then_some(Keyed::Objects(keys)))
    }

    // How many numbers it has.
    pub(super) fn width(&self) -> usize {
        if let Keyed::Numbers { keys, .. } = self { keys.width } else { 1 }
    }

    // The times of its first and its last key.
    pub(super) fn ends(&self) -> [f32; 2] {
        match self {
            Keyed::Numbers { keys, .. } => [keys.time(0), keys.time(keys.len - 1)],
            Keyed::Objects(keys) => [keys[0].0, keys[keys.len() - 1].0],
        }
    }

    // Appends each of its numbers.
    pub(super) fn values(&self, time: f32, out: &mut Vec<f32>) {
        match self {
            Keyed::Numbers { keys, repeats } => keys.values(within(time, self.ends(), *repeats), out),
            Keyed::Objects(keys) => {
                let after = keys.partition_point(|key| key.0 <= time);
                out.push(keys[after.saturating_sub(1)].1 as f32);
            }
        }
    }
}

// Whether the curve repeats before its first key or after its last. If not, it stays as it is there.
fn outside(curve: &Struct, name: &'static str) -> Result<bool, Refused> {
    match curve.whole(name)? {
        0 => Err(BACK_AND_FORTH),
        1 => Ok(true),
        2 => Ok(false),
        _ => Err(Refused::Malformed(name)),
    }
}

fn within(time: f32, [first, last]: [f32; 2], [before, after]: [bool; 2]) -> f32 {
    if (before && time < first || after && time > last) && last > first { first + (time - first).rem_euclid(last - first) } else { time }
}

impl Keys<'_> {
    fn float(&self, key: usize, word: usize) -> f32 {
        f32::from_le_bytes(self.words[key * self.stride + word])
    }

    fn time(&self, key: usize) -> f32 {
        self.float(key, 0)
    }

    fn values(&self, time: f32, out: &mut Vec<f32>) {
        let after = partition(self.len, |key| self.time(key) <= time);
        out.extend((0..self.width).map(|n| match after {
            0 => self.float(0, 1 + n),
            after if after == self.len => self.float(after - 1, 1 + n),
            after => between(self.side(after - 1, n, true), self.side(after, n, false), time),
        }));
    }

    // One number of a key, with its slope to the right or to the left.
    fn side(&self, key: usize, n: usize, right: bool) -> Side {
        let (width, third) = (self.width, 1.0 / 3.0);
        // The mode has a bit for the left and one for the right.
        let mode = if self.weighted { u32::from_le_bytes(self.words[key * self.stride + 1 + 3 * width]) } else { 0 };
        let stated = mode & if right { 2 } else { 1 } != 0;
        let right = usize::from(right);
        Side {
            time: self.time(key),
            value: self.float(key, 1 + n),
            slope: self.float(key, 1 + (1 + right) * width + n),
            weight: if stated { self.float(key, 2 + (3 + right) * width + n).clamp(0.0, 1.0) } else { third },
        }
    }
}

// The curve between two keys is a Bézier one, whose middle points lie on the slopes, as far along as the weights say.
fn between(left: Side, right: Side, time: f32) -> f32 {
    if !(left.slope.is_finite() && right.slope.is_finite()) {
        return left.value;
    }
    let long = right.time - left.time;
    let part = (time - left.time) / long;
    let bezier = |[a, b, c, d]: [f32; 4], at: f32| {
        let left = 1.0 - at;
        left * left * left * a + 3.0 * left * left * at * b + 3.0 * left * at * at * c + at * at * at * d
    };
    // Its time runs evenly if both weights are a third.
    let at = if left.weight == right.weight && left.weight == 1.0 / 3.0 { part } else {
        // It never goes back, so halving finds the place, to the last bit of a float.
        let (mut low, mut high) = (0.0, 1.0);
        for _ in 0..f32::MANTISSA_DIGITS {
            let middle = (low + high) / 2.0;
            if bezier([0.0, left.weight, 1.0 - right.weight, 1.0], middle) <= part { low = middle } else { high = middle }
        }
        (low + high) / 2.0
    };
    bezier([left.value, left.value + left.weight * long * left.slope, right.value - right.weight * long * right.slope, right.value], at)
}
