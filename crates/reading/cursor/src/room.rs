// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::Refused;

const REFUSED: Refused = Refused::Malformed("a size");

/// Grows `out` to at least `len` bytes. Fails with [`Refused::Malformed`] if there is no memory for them.
pub fn room(out: &mut Vec<u8>, len: usize) -> Result<(), Refused> {
    if let Some(more) = len.checked_sub(out.len()) {
        out.try_reserve(more).map_err(|_| REFUSED)?;
        out.resize(len, 0);
    }
    Ok(())
}

/// Reserves memory in `out` for `len` bytes and no more, for what is then read into it part by part with [`room`]. Fails with
/// [`Refused::Malformed`] if there is none.
pub fn reserve(out: &mut Vec<u8>, len: usize) -> Result<(), Refused> {
    out.try_reserve_exact(len.saturating_sub(out.len())).map_err(|_| REFUSED)
}
