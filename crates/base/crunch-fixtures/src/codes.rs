// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

/// Writes bits from the highest of each byte on, as Crunch reads them.
#[derive(Debug, Default)]
pub struct Bits {
    bytes: Vec<u8>,
    count: usize,
}

impl Bits {
    /// Adds the lowest `wide` bits of `number`.
    pub fn put(&mut self, number: usize, wide: u32) {
        for bit in (0..wide).rev() {
            if self.count.is_multiple_of(8) {
                self.bytes.push(0);
            }
            *self.bytes.last_mut().expect("holds a byte") |= ((number >> bit & 1) as u8) << (7 - self.count % 8);
            self.count += 1;
        }
    }

    /// Returns the bytes, the last filled up with zeros.
    pub fn bytes(self) -> Vec<u8> {
        self.bytes
    }
}

// A canonical Huffman table: the length of each symbol's code, and the code.
pub(crate) struct Codes(Vec<(u32, usize)>);

impl Codes {
    // All codes of `symbols` symbols are of one length. If they are skewed, those of the first are of 1 to 16 bits, and the
    // rest of 16, for which there must be room.
    pub(crate) fn of(symbols: usize, skewed: bool) -> Codes {
        let even = symbols.next_power_of_two().ilog2().max(1);
        // Each of the first takes half of the room that is left. Those after them must all fit in the last of it.
        let halves = if skewed { 15 - even } else { 0 };
        Codes::new((0..symbols as u32).map(|n| if n < halves { n + 1 } else { halves + even + 1 - u32::from(halves == 0) }).collect())
    }

    fn new(lengths: Vec<u32>) -> Codes {
        let (mut codes, mut code) = (vec![(0, 0); lengths.len()], 0);
        for length in 1..=16 {
            code <<= 1;
            for (symbol, _) in lengths.iter().enumerate().filter(|held| *held.1 == length) {
                codes[symbol] = (length, code);
                code += 1;
            }
        }
        Codes(codes)
    }

    pub(crate) fn put(&self, symbol: usize, bits: &mut Bits) {
        let (length, code) = self.0[symbol];
        bits.put(code, length);
    }

    // The lengths are coded by a table whose codes are of four to six bits, with a run for each repeated length.
    pub(crate) fn store(&self, bits: &mut Bits) {
        const ORDER: [u32; 21] = [17, 18, 19, 20, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15, 16];
        let table = Codes::new((0..21).map(|symbol| 4 + symbol % 3).collect());
        bits.put(self.0.len(), 14);
        bits.put(21, 5);
        ORDER.iter().for_each(|symbol| bits.put(4 + *symbol as usize % 3, 3));
        let mut rest: Vec<u32> = self.0.iter().map(|held| held.0).collect();
        while let Some(&length) = rest.first() {
            table.put(length as usize, bits);
            rest.remove(0);
            let run = rest.iter().take_while(|&&next| next == length).count().min(70);
            let repeated = match run {
                0..=2 => 0,
                3..=6 => {
                    table.put(19, bits);
                    bits.put(run - 3, 2);
                    run
                }
                _ => {
                    table.put(20, bits);
                    bits.put(run - 7, 6);
                    run
                }
            };
            rest.drain(..repeated);
        }
    }
}
