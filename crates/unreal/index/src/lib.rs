// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the index of every container of Unreal's shares, a pak's and an IoStore's alike: the keys a caller brings to
//! open it, which of its files a walk keeps, and their paths held once.

#![warn(missing_debug_implementations)]

mod keep;
mod key;
mod paths;

pub use keep::{All, Keep, KeptNames};
pub use key::{Key, Keys, NotAKey};
pub use paths::{mount_point, Paths};

use read_at::ReadAt;
use urtext_cursor::Refused;

/// The `size` bytes of `source` from `offset`, decrypted with `key` where one is given; refused past its end.
pub fn region(source: &dyn ReadAt, (offset, size): (u64, u64), key: Option<&Key>) -> Result<Vec<u8>, Refused> {
    let fits = offset.checked_add(size).is_some_and(|end| end <= source.len());
    if !fits || key.is_some() && size % 16 != 0 {
        return Err(Refused::Layout("an index's place"));
    }
    let mut bytes = vec![0u8; size as usize];
    source.read_at(offset, &mut bytes)?;
    if let Some(key) = key {
        key.decrypt(&mut bytes);
    }
    Ok(bytes)
}
