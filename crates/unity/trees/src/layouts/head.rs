// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt;

use super::line::number;
use crate::{Hash128, Kind};

const SCRIPT: &str = "script";

/// Writes the kind as a layout of it [begins](crate::Trees::supply): `33 9d1630b1d7e3bc24abe46e5860a2a179`.
impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {:?}", self.class, self.hash)?;
        self.script.map_or(Ok(()), |script| write!(f, " {SCRIPT} {script:?}"))
    }
}

// Reads the first line of a layout, and returns what follows the hashes.
pub(super) fn headed(line: &str) -> Option<(Kind, &str)> {
    let (class, rest) = line.split_once(' ')?;
    let (hash, rest) = rest.split_once(' ')?;
    let kind = Kind::new(number(class)?, hashed(hash)?);
    if kind.hash == Hash128::default() {
        return None;
    }
    let Some((SCRIPT, script)) = rest.split_once(' ') else { return Some((kind, rest)) };
    let (script, rest) = script.split_once(' ')?;
    Some((kind.of_script(hashed(script)?), rest))
}

fn hashed(digits: &str) -> Option<Hash128> {
    let value = u128::from_str_radix(digits, 16).ok()?;
    Some(Hash128(value.to_be_bytes())).filter(|hash| format!("{hash:?}").eq_ignore_ascii_case(digits))
}
