// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use aes::cipher::consts::U16;
use aes::cipher::inout::InOutBuf;
use aes::cipher::{BlockCipherDecrypt, KeyInit};
use aes::Aes256;
use std::fmt;

/// A container's AES-256 key, which its caller brings: never shown, logged or written by this crate.
#[derive(Clone)]
pub struct Key(Aes256);

impl Key {
    /// The key of these 32 bytes.
    pub fn new(key: [u8; 32]) -> Key {
        Key(Aes256::new(&key.into()))
    }

    /// Decrypts the whole AES blocks of `bytes` in place, any bytes after the last left as they are.
    pub fn decrypt(&self, bytes: &mut [u8]) {
        let (blocks, _) = InOutBuf::from(bytes).into_chunks::<U16>();
        self.0.decrypt_blocks_inout(blocks);
    }
}

impl fmt::Debug for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Key(..)")
    }
}

/// The keys a caller brings, each tried on a container until one opens it.
#[derive(Clone, Debug, Default)]
pub struct Keys(Vec<Key>);

impl Keys {
    /// Adds `key` to those tried.
    pub fn add(&mut self, key: Key) {
        self.0.push(key);
    }

    /// How many keys are held.
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Whether no key is held.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The first key that turns `first`, an index's first bytes, into the start of a mount point.
    pub fn opening(&self, first: &[u8; 16]) -> Option<&Key> {
        self.0.iter().find(|key| {
            let mut block = *first;
            key.decrypt(&mut block);
            let len = i32::from_le_bytes([block[0], block[1], block[2], block[3]]);
            (4..=1024).contains(&len) && block[4..7] == *b"../"
        })
    }
}

impl FromIterator<[u8; 32]> for Keys {
    fn from_iter<T: IntoIterator<Item = [u8; 32]>>(keys: T) -> Keys {
        Keys(keys.into_iter().map(Key::new).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_is_never_shown() {
        let keys: Keys = [[7; 32]].into_iter().collect();
        assert_eq!(format!("{:?} {keys:?}", Key::new([7; 32])), "Key(..) Keys([Key(..)])");
    }
}
