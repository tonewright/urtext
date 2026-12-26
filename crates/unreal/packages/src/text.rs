// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::borrow::Cow;
use crate::versions::Versions;
use urtext_cursor::{Cursor, Refused};

// Texts one in another, deeper than any author nests them.
const DEEPEST: usize = 16;

/// Reads a text the engine translates: what its author wrote, or the pattern it is made by; none where it is a number or a
/// date, or an entry of a table of strings.
pub(crate) fn text<'a>(c: &mut Cursor<'a>, versions: Versions) -> Result<Option<Cow<'a, str>>, Refused> {
    nested(c, versions, 0)
}

fn nested<'a>(c: &mut Cursor<'a>, versions: Versions, depth: usize) -> Result<Option<Cow<'a, str>>, Refused> {
    if depth == DEEPEST {
        return Err(Refused::Layout("a text, one too deep in another"));
    }
    let strings = |c: &mut Cursor, n: usize| (0..n).try_for_each(|_| c.fstring().map(|_| ()));
    c.skip(4)?;
    Ok(match c.u8()? as i8 {
        -1 if c.bool()? => Some(c.fstring()?),
        -1 => Some(Cow::Borrowed("")),
        0 => {
            strings(c, 2)?;
            Some(c.fstring()?)
        }
        kind @ 1..=3 => {
            let pattern = nested(c, versions, depth + 1)?;
            for _ in 0..c.count()? {
                strings(c, usize::from(kind != 2))?;
                argument(c, versions, kind == 3, depth + 1)?;
            }
            pattern
        }
        kind @ 4..=6 => {
            strings(c, usize::from(kind == 6))?;
            argument(c, versions, false, depth + 1)?;
            if c.bool()? {
                c.bool()?;
                c.bool()?;
                c.skip(1 + 4 * 4)?;
            }
            strings(c, 1)?;
            None
        }
        kind @ 7..=9 => {
            c.skip(if kind == 9 { 8 + 2 } else { 8 + 1 })?;
            strings(c, 2)?;
            None
        }
        10 => {
            let of = nested(c, versions, depth + 1)?;
            c.skip(1)?;
            of
        }
        11 => {
            c.skip(8)?;
            strings(c, 1)?;
            None
        }
        _ => return Err(Refused::Layout("a text's kind")),
    })
}

// A value put in a pattern; one a blueprint puts there is of four bytes in Unreal 4 where it is a whole number.
fn argument(c: &mut Cursor, versions: Versions, listed: bool, depth: usize) -> Result<(), Refused> {
    match c.u8()? {
        0 if listed && !versions.five() => c.skip(4),
        0 | 1 | 3 | 5 => c.skip(8),
        2 => c.skip(4),
        4 => nested(c, versions, depth).map(|_| ()),
        _ => Err(Refused::Layout("a text's argument")),
    }
}
