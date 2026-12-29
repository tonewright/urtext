// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the indexes of paks and IoStore containers have in common: the codecs they name, the keys that open them,
//! the choice of files to keep, and the paths of those files.

#![warn(missing_debug_implementations)]

mod codecs;
mod keep;
mod key;
mod paths;

pub use codecs::{codec_names, Codecs};
pub use keep::{All, Keep, KeptNames};
pub use key::{unopened, Key, Keys, NotAKey};
pub use paths::{mount_point, Paths};

use read_at::ReadAt;
use urtext_cursor::Refused;
use urtext_fields::Guid;

/// The bytes that AES encrypts at a time. What is encrypted is padded to a multiple of them.
pub const CIPHER_BLOCK: u64 = 16;

/// Returns the first of `keys` that decrypts the index at `offset` of `source`, whose key is named `guid`. Fails with
/// [`Refused::NoKey`] if none does.
pub fn unlock(source: &dyn ReadAt, offset: u64, keys: &Keys, guid: Guid) -> Result<Key, Refused> {
    let first = region(source, (offset, CIPHER_BLOCK), None)?;
    keys.opening(first.first_chunk().expect("as long as asked")).cloned().ok_or_else(|| unopened(guid))
}

/// Reads the `size` bytes of `source` from `offset`, and decrypts them if a `key` is given. Fails with
/// [`Refused::Malformed`] if they end past the source, or if `key` is given and `size` is not a multiple of [`CIPHER_BLOCK`].
pub fn region(source: &dyn ReadAt, (offset, size): (u64, u64), key: Option<&Key>) -> Result<Vec<u8>, Refused> {
    let fits = offset.checked_add(size).is_some_and(|end| end <= source.len());
    if !fits || key.is_some() && size % CIPHER_BLOCK != 0 {
        return Err(Refused::Malformed("an index's place"));
    }
    let mut bytes = vec![0u8; size as usize];
    source.read_at(offset, &mut bytes)?;
    if let Some(key) = key {
        key.decrypt(&mut bytes);
    }
    Ok(bytes)
}
