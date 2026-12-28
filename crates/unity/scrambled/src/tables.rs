// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt;
use std::ops::Range;
use std::str::FromStr;
use std::sync::Arc;

use aes::cipher::{BlockCipherEncrypt, KeyInit};
use aes::Aes128;
use urtext_archive::Unscramble;
use urtext_cursor::{unhex, Refused};

const ROUNDS: usize = 3;
const COLUMNS: usize = 8;
const SIZE: usize = ScrambleTables::SIZE;
const ORDERS: usize = ROUNDS * 16;
// Only this many bytes of a list or a block are scrambled.
const MOST: usize = 128;
// The bytes that are mixed first, and those that are mixed after them and then encrypted.
const MARKED: Range<usize> = 4..20;
const SEEDED: Range<usize> = 20..36;
// What `MARKED` begins with once it is restored.
const MARK: &[u8] = b"mhynewec";
// Where the bytes that a block was packed into begin.
pub(crate) const PACKED: usize = 28;
// Where the part of a block that goes through the stream begins.
const STREAMED: usize = 36;

/// The tables that a game scrambles its archives by. The caller supplies them, as it does a key, and they are never
/// printed or logged. A copy shares them.
#[derive(Clone)]
pub struct ScrambleTables(pub(crate) Arc<Tables>);

pub(crate) struct Tables {
    // For each round, the byte that each of 16 comes from.
    orders: [[u8; 16]; ROUNDS],
    // What each byte becomes in a round, by its column.
    values: [[u8; 256]; COLUMNS],
    // The state that the stream of the last step starts from.
    state: [u8; 256],
}

impl fmt::Debug for ScrambleTables {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ScrambleTables(..)")
    }
}

/// The error for a text or for bytes that are not tables. It contains neither.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotTables;

impl fmt::Display for NotTables {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "the tables are {SIZE} bytes, or twice as many hexadecimal digits, and begin with three orders of 16 bytes")
    }
}

impl std::error::Error for NotTables {}

impl FromStr for ScrambleTables {
    type Err = NotTables;

    /// Parses the bytes that [`ScrambleTables::new`] takes from hexadecimal digits. Spaces and line breaks are ignored.
    fn from_str(text: &str) -> Result<ScrambleTables, NotTables> {
        let digits: String = text.split_whitespace().collect();
        ScrambleTables::new(&unhex(&digits).and_then(|bytes| bytes.try_into().ok()).ok_or(NotTables)?)
    }
}

impl ScrambleTables {
    /// The number of bytes in all the tables.
    pub const SIZE: usize = ORDERS + COLUMNS * 2 + 1024 + 256;

    /// Creates the tables from their bytes, one table after another. Restoring takes three rounds over 16 bytes, and then
    /// a stream over the bytes that follow. In a round each byte is taken from its place, multiplied, substituted, and
    /// combined with the key.
    ///
    /// | Bytes | Table |
    /// | ---: | :--- |
    /// | 48 | for each round, the last first, the place that each of the 16 bytes is taken from |
    /// | 8 | the key: a byte for each byte of 8, which `xor` combines with the result |
    /// | 8 | the factors: a byte for each byte of 8, which multiplies it in the field that AES uses |
    /// | 1024 | four substitutions of 256 bytes, for each byte of 4 |
    /// | 256 | the state that the stream starts from |
    ///
    /// Fails if a round does not take each byte once.
    pub fn new(bytes: &[u8; SIZE]) -> Result<ScrambleTables, NotTables> {
        let (orders, rest) = bytes.split_at(ORDERS);
        let whole = |order: &[u8]| (0..16).all(|place| order.contains(&place));
        if !orders.chunks(16).all(whole) {
            return Err(NotTables);
        }
        let (key, rest) = rest.split_at(COLUMNS);
        let (factors, rest) = rest.split_at(COLUMNS);
        let (substitutions, state) = rest.split_at(1024);
        Ok(ScrambleTables(Arc::new(Tables {
            orders: std::array::from_fn(|round| std::array::from_fn(|n| orders[(ROUNDS - 1 - round) * 16 + n])),
            values: std::array::from_fn(|column| {
                let substitution = &substitutions[column % 4 * 256..];
                std::array::from_fn(|byte| key[column] ^ substitution[usize::from(product(factors[column], byte as u8))])
            }),
            state: state.try_into().expect("is what is left"),
        })))
    }
}

impl Tables {
    // Restores the start of `bytes`. All but its first `streamed` bytes went through the stream. `None` if other tables
    // scrambled it.
    pub(crate) fn restore(&self, bytes: &mut [u8], streamed: usize) -> Option<()> {
        let len = bytes.len().min(MOST);
        let bytes = &mut bytes[..len];
        self.mix(bytes.get_mut(MARKED)?);
        if !bytes[MARKED].starts_with(MARK) {
            return None;
        }
        // Too short for the other steps, and left as it is.
        if len < SEEDED.end {
            return Some(());
        }
        self.mix(&mut bytes[SEEDED]);
        let (key, rest) = bytes.split_at_mut(SEEDED.start);
        let (block, _) = rest.split_first_chunk_mut::<16>().expect("holds 36 bytes");
        Aes128::new_from_slice(&key[..16]).expect("a key of 16 bytes").encrypt_block(block.into());
        let (seed, ways) = (block[..8].try_into().expect("8 bytes"), block[8..].try_into().expect("8 bytes"));
        self.stream(bytes.get_mut(streamed..).unwrap_or_default(), seed, ways);
        Some(())
    }

    fn mix(&self, block: &mut [u8]) {
        for order in &self.orders {
            let from: [u8; 16] = (&*block).try_into().expect("16 bytes");
            for (n, byte) in block.iter_mut().enumerate() {
                *byte = self.values[n % COLUMNS][usize::from(from[usize::from(order[n])])];
            }
        }
    }

    // RC4, but it starts from a state of the game's, and `ways` says how each byte of the stream is put in.
    fn stream(&self, bytes: &mut [u8], seed: [u8; 8], ways: [u8; 8]) {
        let (mut state, mut other) = (self.state, 0u8);
        for n in 0..256 {
            other = other.wrapping_add(state[n]).wrapping_add(seed[n % 8]);
            state.swap(n, usize::from(other));
        }
        other = 0;
        for (n, byte) in (1..256).zip(bytes) {
            other = other.wrapping_add(state[n]);
            state.swap(n, usize::from(other));
            let key = state[usize::from(state[n].wrapping_add(state[usize::from(other)]))];
            *byte = match ways[n % 8] % 3 {
                0 => *byte ^ key,
                1 => byte.wrapping_sub(key),
                _ => byte.wrapping_add(key),
            };
        }
    }
}

impl Unscramble for Tables {
    fn unscramble<'b>(&self, block: &'b mut [u8]) -> Result<&'b [u8], Refused> {
        self.restore(block, STREAMED).ok_or(Refused::Corrupt)?;
        block.get(PACKED..).ok_or(Refused::Corrupt)
    }
}

// In the field that AES uses.
fn product(one: u8, other: u8) -> u8 {
    let doubled = |byte: u8| byte << 1 ^ if byte & 0x80 == 0 { 0 } else { 0x1b };
    let powers = std::iter::successors(Some(one), |&power| Some(doubled(power)));
    powers.take(8).enumerate().filter(|(bit, _)| other >> bit & 1 != 0).fold(0, |sum, (_, power)| sum ^ power)
}
