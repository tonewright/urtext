// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use aes::cipher::consts::U16;
use aes::cipher::inout::InOutBuf;
use aes::cipher::{BlockCipherDecrypt, KeyInit};
use aes::Aes256;
use std::fmt;
use std::str::FromStr;

use urtext_cursor::{unhex, Refused};
use urtext_fields::{Guid, LONGEST_NAME};

/// Returns the error for a file whose key, named `guid`, the caller lacks.
pub fn unopened(guid: Guid) -> Refused {
    Refused::NoKey(Some(guid.spelled()))
}

/// The AES-256 key of a pak or an IoStore container. The caller supplies it, and it is never printed or logged.
#[derive(Clone)]
pub struct Key(Aes256);

impl Key {
    /// Creates a key from its 32 bytes.
    pub fn new(key: [u8; 32]) -> Key {
        Key(Aes256::new(&key.into()))
    }

    /// Decrypts `bytes` in place. Bytes after the last whole 16-byte block are left as they are.
    pub fn decrypt(&self, bytes: &mut [u8]) {
        let (blocks, _) = InOutBuf::from(bytes).into_chunks::<U16>();
        self.0.decrypt_blocks_inout(blocks);
    }
}

impl FromStr for Key {
    type Err = NotAKey;

    /// Parses a key from 64 hexadecimal digits, with or without `0x` before them.
    fn from_str(text: &str) -> Result<Key, NotAKey> {
        let digits = text.strip_prefix("0x").or(text.strip_prefix("0X")).unwrap_or(text);
        let key: Option<[u8; 32]> = unhex(digits).and_then(|bytes| bytes.try_into().ok());
        key.map(Key::new).ok_or(NotAKey)
    }
}

/// The error for a text that is not a key. It does not contain the text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotAKey;

impl fmt::Display for NotAKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a key is 64 hexadecimal digits")
    }
}

impl std::error::Error for NotAKey {}

impl fmt::Debug for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Key(..)")
    }
}

/// The caller's keys, tried in order on each encrypted pak or container.
#[derive(Clone, Debug, Default)]
pub struct Keys(Vec<Key>);

impl Keys {
    /// Returns every key that `text` spells, whatever is between them: a list of keys, or the JSON that other tools keep
    /// them in. A word is passed over, unless it is so long that it must be a mistyped key.
    pub fn in_text(text: &str) -> Result<Keys, NotAKey> {
        // The longest word that belongs beside a key is a hash of 40 digits.
        let mistyped = |word: &str| word.len() >= 48;
        let words = text.split(|c: char| !c.is_alphanumeric());
        words.map(|word| (word, word.parse::<Key>())).filter(|(word, key)| key.is_ok() || mistyped(word)).map(|(_, key)| key).collect()
    }

    /// Adds `key` after those already held.
    pub fn add(&mut self, key: Key) {
        self.0.push(key);
    }

    /// The number of keys.
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Whether there are no keys.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Returns the first key that decrypts `first`, the first 16 bytes of an index, to the start of a mount point.
    pub fn opening(&self, first: &[u8; 16]) -> Option<&Key> {
        self.0.iter().find(|key| {
            let mut block = *first;
            key.decrypt(&mut block);
            let len = i32::from_le_bytes([block[0], block[1], block[2], block[3]]);
            // From `../` with its null to the longest path.
            (4..=LONGEST_NAME as i32).contains(&len) && block[4..7] == *b"../"
        })
    }
}

impl FromIterator<Key> for Keys {
    fn from_iter<T: IntoIterator<Item = Key>>(keys: T) -> Keys {
        Keys(keys.into_iter().collect())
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
    fn a_key_is_spelled_in_64_hex_digits_and_nothing_else_is_one() {
        let block = |key: Key| {
            let mut block = [9; 16];
            key.decrypt(&mut block);
            block
        };
        let bytes = std::array::from_fn(|n| 0xa0 + n as u8);
        let spelled: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
        for text in [spelled.clone(), format!("0x{}", spelled.to_uppercase())] {
            assert_eq!(text.parse::<Key>().map(block), Ok(block(Key::new(bytes))), "{text}");
        }
        for text in ["", &spelled[1..], &spelled[2..], &format!("{spelled}00"), &format!("{}g", &spelled[1..])] {
            assert_eq!(text.parse::<Key>().err(), Some(NotAKey), "{text}");
        }
    }

    #[test]
    fn a_text_gives_each_key_it_spells_and_is_refused_for_a_mistyped_one() {
        let (key, other) = ("0aF".repeat(22), "1".repeat(64));
        let count = |text: String| Keys::in_text(&text).map(|keys| keys.len());
        assert_eq!(count(format!("main=0x{},{other}; short 12ab {}", &key[..64], &key[..40])), Ok(2));
        assert_eq!(count(format!(r#"{{"mainKey":"0x{other}","dynamicKeys":[{{"guid":"{}","key":"{}"}}]}}"#, &key[..32], &key[..64])), Ok(2));
        for wrong in [&key[..63], &key[..65], &other.replacen('1', "l", 1)] {
            assert_eq!(count(format!("{other}\n{wrong}")), Err(NotAKey));
        }
    }

    #[test]
    fn a_key_is_never_shown() {
        let keys: Keys = [[7u8; 32]].into_iter().collect();
        assert_eq!(format!("{:?} {keys:?}", Key::new([7; 32])), "Key(..) Keys([Key(..)])");
    }
}
