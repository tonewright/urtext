// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use urtext_cursor::{Cursor, Refused};

/// A struct that is a few numbers, as a vector, a rotation or a colour is: each by its name, in the order the engine writes
/// them. A colour of bytes is written blue first.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Numbers {
    pub(crate) names: &'static [&'static str],
    pub(crate) held: [f64; 4],
    pub(crate) single: bool,
}

/// How each number of such a struct is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Width {
    // Eight bytes from Unreal 5 on and four before.
    Real,
    Float,
    Double,
    Signed,
    Unsigned,
    Byte,
}

impl Numbers {
    /// Each number, by its name.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = (&'static str, f64)> + '_ {
        self.names.iter().zip(self.held).map(|(name, number)| (*name, number))
    }

    /// The number named `name` (`X`, `Yaw`, `R`).
    pub fn get(&self, name: &str) -> Option<f64> {
        self.iter().find(|(held, _)| *held == name).map(|(_, number)| number)
    }

    /// Whether each was written as a float of four bytes, and so says no more than an `f32` does.
    pub fn single(&self) -> bool {
        self.single
    }

    pub(crate) fn zero(names: &'static [&'static str], width: Width, five: bool) -> Numbers {
        Numbers { names, held: [0.0; 4], single: width == Width::Float || width == Width::Real && !five }
    }

    pub(crate) fn read(c: &mut Cursor, names: &'static [&'static str], width: Width, five: bool) -> Result<Numbers, Refused> {
        let mut read = Numbers::zero(names, width, five);
        for number in read.held.iter_mut().take(names.len()) {
            *number = match width {
                Width::Real if five => f64::from_bits(c.u64()?),
                Width::Double => f64::from_bits(c.u64()?),
                Width::Real | Width::Float => c.f32()?.into(),
                Width::Signed => c.i32()?.into(),
                Width::Unsigned => c.u32()?.into(),
                Width::Byte => c.u8()?.into(),
            };
        }
        Ok(read)
    }
}
