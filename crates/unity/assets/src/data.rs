// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::ops::Range;

use urtext_cursor::Refused;
use urtext_trees::{Struct, Value};

use crate::fields::{within, Needs};

/// Where the largest part of an asset lies.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Data<'v> {
    /// In the object itself.
    Held(&'v [u8]),
    /// In another file of the game.
    Streamed {
        /// The file's name, as the object states it (`archive:/CAB-1/CAB-1.resS`).
        path: &'v str,
        /// The bytes of that file.
        range: Range<u64>,
    },
}

impl<'v> Data<'v> {
    // `held` are the bytes in the object, which are empty if its `m_StreamData` names a file.
    pub(crate) fn of(object: &Struct<'v>, held: &'v [u8]) -> Result<Data<'v>, Refused> {
        const STREAM: &str = "m_StreamData";
        let stream = object.part(STREAM)?;
        let size = within(STREAM, stream.number("size"))?;
        if size == 0 {
            return Ok(Data::Held(held));
        }
        let Some(Value::Unsigned(at)) = stream.get("offset") else { return Err(Refused::Malformed(STREAM)) };
        let end = at.checked_add(size.into()).filter(|_| held.is_empty()).ok_or(Refused::Malformed(STREAM))?;
        Ok(Data::Streamed { path: within(STREAM, stream.text("path"))?, range: at..end })
    }

    // Without the first `size` bytes, or `None` if there are fewer.
    pub(crate) fn after(&self, size: usize) -> Option<Data<'v>> {
        Some(match self {
            Data::Held(bytes) => Data::Held(bytes.get(size..)?),
            Data::Streamed { path, range } => {
                let start = range.start.checked_add(size as u64).filter(|&start| start <= range.end)?;
                Data::Streamed { path, range: start..range.end }
            }
        })
    }
}
