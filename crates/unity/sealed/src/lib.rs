// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The form of what Urtext gives a host to save: a mark, a version and a checksum before the bytes.

#![warn(missing_debug_implementations)]

use urtext_cursor::{Cursor, Refused};

// The bytes before the body: the mark, the form and a checksum of the body.
const HEAD: usize = 12;
const DAMAGED: Refused = Refused::Malformed("what was saved");

/// Returns the body that `write` adds, in the form that what Urtext itself saves has. `mark` says what it is, and `form` is
/// the version of its layout.
pub fn sealed(mark: &[u8; 4], form: u32, write: impl FnOnce(&mut Vec<u8>)) -> Vec<u8> {
    let mut bytes = [&mark[..], &form.to_le_bytes(), &[0; 4]].concat();
    write(&mut bytes);
    let sum = crc32fast::hash(&bytes[HEAD..]);
    bytes[HEAD - 4..HEAD].copy_from_slice(&sum.to_le_bytes());
    bytes
}

/// Returns the body of what [`sealed`] returned, and its checksum.
///
/// Fails with [`Refused::Magic`] for anything else, with [`Refused::Version`] for another form, and with
/// [`Refused::Malformed`] if a byte of the body changed.
pub fn unsealed<'b>(mark: &[u8; 4], form: u32, bytes: &'b [u8]) -> Result<(&'b [u8], u32), Refused> {
    let mut c = Cursor::new(bytes);
    if bytes.len() < HEAD || c.take(4)? != mark {
        return Err(Refused::Magic);
    }
    match c.u32()? {
        stated if stated != form => return Err(Refused::Version(stated)),
        _ => {}
    }
    let (sum, body) = (c.u32()?, &bytes[HEAD..]);
    if crc32fast::hash(body) == sum { Ok((body, sum)) } else { Err(DAMAGED) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_saved_comes_back_unless_a_byte_of_it_changed() {
        let (mark, held) = (b"test", sealed(b"test", 2, |out| out.extend(b"body")));
        assert_eq!(unsealed(mark, 2, &held).map(|(body, _)| body), Ok(&b"body"[..]));
        assert_eq!(unsealed(mark, 3, &held), Err(Refused::Version(2)));
        assert_eq!(unsealed(b"tree", 2, &held), Err(Refused::Magic));
        assert_eq!(unsealed(mark, 2, &held[..11]), Err(Refused::Magic));
        for at in 8..held.len() {
            let mut damaged = held.clone();
            damaged[at] ^= 1;
            assert_eq!(unsealed(mark, 2, &damaged), Err(DAMAGED), "{at}");
        }
    }
}
