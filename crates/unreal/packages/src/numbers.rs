// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use urtext_cursor::{Cursor, Refused};

/// A struct of one to four named numbers, such as a vector, a rotation or a colour. The numbers are in the order the
/// engine writes them, so a colour of bytes has blue first.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Numbers {
    pub(crate) names: &'static [&'static str],
    pub(crate) held: [f64; 4],
    pub(crate) single: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Width {
    // Eight bytes in Unreal 5, four before.
    Real,
    Float,
    Double,
    Signed,
    Unsigned,
    Byte,
}

impl Numbers {
    /// Returns each number with its name, in order.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = (&'static str, f64)> + '_ {
        self.names.iter().zip(self.held).map(|(name, number)| (*name, number))
    }

    /// Returns the number named `name` (`X`, `Yaw`, `R`), or `None` if the struct has no such number.
    pub fn get(&self, name: &str) -> Option<f64> {
        self.iter().find(|(held, _)| *held == name).map(|(_, number)| number)
    }

    /// Returns whether the numbers were stored as four-byte floats, so that an `f32` holds each exactly.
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
