// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use urtext_cursor::{Cursor, Refused};

const EDITOR: u8 = 1;
const RENDERING: u8 = 2;

pub(crate) const SIZE: usize = 2;

// `FStripDataFlags`: whether editor data and render data were left out, then bits of the class that wrote it.
pub(crate) struct Stripped {
    pub(crate) editor: bool,
    pub(crate) rendering: bool,
    pub(crate) class: u8,
}

pub(crate) fn read(c: &mut Cursor) -> Result<Stripped, Refused> {
    let every = c.u8()?;
    Ok(Stripped { editor: every & EDITOR != 0, rendering: every & RENDERING != 0, class: c.u8()? })
}
