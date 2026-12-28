// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::borrow::Cow;
use crate::versions::Versions;
use urtext_cursor::{Cursor, Refused};
use urtext_fields::Fields;

// Deeper than any author nests texts.
const DEEPEST: usize = 16;

// How a text was made.
const NONE: i8 = -1;
const PLAIN: i8 = 0;
const NAMED: i8 = 1;
const ORDERED: i8 = 2;
const LISTED: i8 = 3;
const NUMBER: i8 = 4;
const CURRENCY: i8 = 6;
const DATE: i8 = 7;
const DATE_AND_TIME: i8 = 9;
const TRANSFORMED: i8 = 10;
const IN_TABLE: i8 = 11;

// The kinds of argument.
const INT: u8 = 0;
const UINT: u8 = 1;
const FLOAT: u8 = 2;
const DOUBLE: u8 = 3;
const TEXT: u8 = 4;
const GENDER: u8 = 5;

// Returns the text as its author wrote it, or the pattern of a formatted text. Returns `None` for a number, a date or
// an entry of a string table.
pub(crate) fn text<'a>(c: &mut Cursor<'a>, versions: Versions) -> Result<Option<Cow<'a, str>>, Refused> {
    nested(c, versions, 0)
}

fn nested<'a>(c: &mut Cursor<'a>, versions: Versions, depth: usize) -> Result<Option<Cow<'a, str>>, Refused> {
    if depth == DEEPEST {
        return Err(Refused::Malformed("the nesting of a text"));
    }
    let strings = |c: &mut Cursor, n: usize| (0..n).try_for_each(|_| c.fstring().map(|_| ()));
    c.skip(4)?;
    Ok(match c.u8()? as i8 {
        NONE if c.bool()? => Some(c.fstring()?),
        NONE => Some(Cow::Borrowed("")),
        PLAIN => {
            strings(c, 2)?;
            Some(c.fstring()?)
        }
        kind @ NAMED..=LISTED => {
            let pattern = nested(c, versions, depth + 1)?;
            for _ in 0..c.count()? {
                strings(c, usize::from(kind != ORDERED))?;
                argument(c, versions, kind == LISTED, depth + 1)?;
            }
            pattern
        }
        kind @ NUMBER..=CURRENCY => {
            strings(c, usize::from(kind == CURRENCY))?;
            argument(c, versions, false, depth + 1)?;
            if c.bool()? {
                c.bool()?;
                c.bool()?;
                c.skip(1 + 4 * 4)?;
            }
            strings(c, 1)?;
            None
        }
        kind @ DATE..=DATE_AND_TIME => {
            c.skip(if kind == DATE_AND_TIME { 8 + 2 } else { 8 + 1 })?;
            strings(c, 2)?;
            None
        }
        TRANSFORMED => {
            let of = nested(c, versions, depth + 1)?;
            c.skip(1)?;
            of
        }
        IN_TABLE => {
            c.skip(8)?;
            strings(c, 1)?;
            None
        }
        _ => return Err(Refused::Malformed("a text's kind")),
    })
}

// An argument of a formatted text. In Unreal 4 a whole number that a blueprint passes takes four bytes.
fn argument(c: &mut Cursor, versions: Versions, listed: bool, depth: usize) -> Result<(), Refused> {
    match c.u8()? {
        INT if listed && !versions.five() => c.skip(4),
        INT | UINT | DOUBLE | GENDER => c.skip(8),
        FLOAT => c.skip(4),
        TEXT => nested(c, versions, depth).map(|_| ()),
        _ => Err(Refused::Malformed("a text's argument")),
    }
}
