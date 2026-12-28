// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::Refused;

const MOST_LENGTH: usize = 16;
// Codes of up to this many bits are looked up at once. Selectors have codes of about 12 bits, and a table of longer ones would
// not stay in a processor's nearest cache.
const LOOKED_UP: usize = 13;
const DAMAGED: Refused = Refused::Corrupt("a table of codes");

// The lengths of a table's codes are coded themselves. A symbol above 16 repeats: 17 and 18 no code, 19 and 20 the last length.
const REPEATS: [(u32, usize); 4] = [(3, 3), (7, 11), (2, 3), (6, 7)];
// The order in which the lengths of those codes are stored, so that the rarest can be left out.
const ORDER: [u8; 21] = [17, 18, 19, 20, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15, 16];

// Reads bits from the highest of each byte on. Past the end it gives zeros, and has then failed.
pub(crate) struct Bits<'a> {
    rest: &'a [u8],
    // The next bits, from the highest on, and how many are there.
    held: u64,
    count: u32,
    // How many bits were added after the last byte, and whether a code was met that is not in its table.
    past: u32,
    unknown: bool,
}

impl<'a> Bits<'a> {
    pub(crate) fn new(bytes: &'a [u8]) -> Bits<'a> {
        Bits { rest: bytes, held: 0, count: 0, past: 0, unknown: false }
    }

    // Makes sure that at least 56 bits are held, which is enough for three codes.
    #[inline(always)]
    pub(crate) fn fill(&mut self) {
        let Some((next, _)) = self.rest.split_first_chunk() else { return self.fill_slowly() };
        // The bits past the last whole byte are held too soon, and are the same when they are taken again.
        self.held |= u64::from_be_bytes(*next) >> self.count;
        self.rest = &self.rest[(63 - self.count) as usize / 8..];
        self.count |= 56;
    }

    #[cold]
    fn fill_slowly(&mut self) {
        while self.count < 56 {
            let byte = self.rest.split_off_first();
            self.held |= u64::from(byte.copied().unwrap_or(0)) << (56 - self.count);
            self.count += 8;
            self.past += if byte.is_some() { 0 } else { 8 };
        }
    }

    #[inline(always)]
    fn skip(&mut self, bits: u32) {
        self.held <<= bits;
        self.count -= bits;
    }

    // `bits` is 1 to 16.
    fn number(&mut self, bits: u32) -> usize {
        self.fill();
        let number = (self.held >> (64 - bits)) as usize;
        self.skip(bits);
        number
    }

    // Whether it gave bits that are not in the bytes, or met a code that is not in its table.
    pub(crate) fn failed(&self) -> bool {
        self.unknown || self.past > self.count
    }
}

// A table of canonical Huffman codes: those of one length follow each other in the order of their symbols, and begin
// where the shorter ones end.
pub(crate) struct Codes {
    // For the next bits, a symbol and in the low 5 bits the length of its code, or 0.
    table: Vec<u32>,
    shift: u32,
    // For each length above those looked up: the first 16 bits that are past its codes, and what to add to the bits of a
    // code to have its place in `sorted`.
    longer: [(u32, i32); MOST_LENGTH + 1],
    sorted: Vec<u16>,
    symbols: usize,
}

impl Codes {
    pub(crate) fn read(bits: &mut Bits) -> Result<Codes, Refused> {
        let symbols = bits.number(14);
        if symbols == 0 {
            return if bits.failed() { Err(DAMAGED) } else { Codes::new(&[]) };
        }
        let (stored, mut lengths) = (bits.number(5), [0; ORDER.len()]);
        for &symbol in ORDER.get(..stored).ok_or(DAMAGED)? {
            lengths[usize::from(symbol)] = bits.number(3) as u8;
        }
        let (coded, mut lengths) = (Codes::new(&lengths)?, Vec::with_capacity(symbols));
        while lengths.len() < symbols {
            let symbol = coded.next(bits);
            if symbol <= MOST_LENGTH {
                lengths.push(symbol as u8);
            } else {
                let (extra, least) = REPEATS[symbol - MOST_LENGTH - 1];
                let length = if symbol < 19 { Some(0) } else { lengths.last().copied().filter(|&last| last > 0) };
                lengths.resize(lengths.len() + least + bits.number(extra), length.ok_or(DAMAGED)?);
            }
            if bits.failed() {
                return Err(DAMAGED);
            }
        }
        if lengths.len() > symbols {
            return Err(DAMAGED);
        }
        Codes::new(&lengths)
    }

    // `lengths` are those of the code of each symbol, or 0 for one without.
    fn new(lengths: &[u8]) -> Result<Codes, Refused> {
        let mut counts = [0_u32; MOST_LENGTH + 1];
        lengths.iter().for_each(|&length| counts[usize::from(length)] += 1);
        counts[0] = 0;
        let longest = counts.iter().rposition(|&count| count > 0).unwrap_or(1).min(LOOKED_UP);
        let (mut table, mut longer, mut places) = (vec![0; 1 << longest], [(0, 0); MOST_LENGTH + 1], [0_usize; MOST_LENGTH + 1]);
        let (mut next, mut before) = ([0_u32; MOST_LENGTH + 1], 0);
        let mut code = 0;
        for length in 1..=MOST_LENGTH {
            code <<= 1;
            (next[length], places[length]) = (code, before);
            code += counts[length];
            // More codes than there are bits for.
            if code > 1 << length {
                return Err(DAMAGED);
            }
            longer[length] = (code << (MOST_LENGTH - length), before as i32 - next[length] as i32);
            before += counts[length] as usize;
        }
        let mut sorted = vec![0; before];
        for (symbol, length) in lengths.iter().map(|&length| usize::from(length)).enumerate().filter(|&(_, length)| length > 0) {
            sorted[places[length]] = symbol as u16;
            places[length] += 1;
            if length <= longest {
                let spare = longest - length;
                let first = (next[length] as usize) << spare;
                table[first..first + (1 << spare)].fill((symbol as u32) << 5 | length as u32);
            }
            next[length] += 1;
        }
        let symbols = lengths.iter().rposition(|&length| length > 0).map_or(0, |last| last + 1);
        Ok(Codes { table, shift: 64 - longest as u32, longer, sorted, symbols })
    }

    // One more than the last symbol that has a code.
    pub(crate) fn symbols(&self) -> usize {
        self.symbols
    }

    pub(crate) fn next(&self, bits: &mut Bits) -> usize {
        bits.fill();
        self.take_if(true, bits)
    }

    // Returns the next symbol of the bits that are held, or 0 if it is not `wanted`. For bits that are no code it is 0, and
    // `bits` has failed. It does not branch on `wanted`, as a processor cannot guess it for the blocks of a picture.
    #[inline(always)]
    pub(crate) fn take_if(&self, wanted: bool, bits: &mut Bits) -> usize {
        let found = self.table[(bits.held >> self.shift) as usize];
        if found == 0 && wanted {
            return self.take_long(bits);
        }
        let found = if wanted { found } else { 0 };
        bits.skip(found & 31);
        (found >> 5) as usize
    }

    #[cold]
    fn take_long(&self, bits: &mut Bits) -> usize {
        let held = (bits.held >> 48) as u32;
        for (length, &(end, place)) in self.longer.iter().enumerate().skip(1) {
            if held < end {
                bits.skip(length as u32);
                return self.sorted[((held >> (MOST_LENGTH - length)) as i32 + place) as usize].into();
            }
        }
        bits.unknown = true;
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // The numbers and their bits, one after another from the highest bit on.
    fn bytes(numbers: &[(u32, u32)]) -> Vec<u8> {
        let bits: String = numbers.iter().map(|&(number, bits)| format!("{number:0width$b}", width = bits as usize)).collect();
        bits.as_bytes().chunks(8).map(|byte| byte.iter().enumerate().map(|(n, bit)| (bit - b'0') << (7 - n)).sum()).collect()
    }

    // A table of `symbols` symbols, whose lengths are given in the four codes below.
    fn table(symbols: u32, coded: &[(u32, u32)]) -> Result<Codes, Refused> {
        // In the order of these, 17 is at 0, 18 at 1, 19 at 2 and 1 at 18.
        let lengths = (0..19).map(|place| (match place { 0 => 1, 18 => 2, 1 | 2 => 3, _ => 0 }, 3));
        let numbers: Vec<_> = [(symbols, 14), (19, 5)].into_iter().chain(lengths).chain(coded.iter().copied()).collect();
        Codes::read(&mut Bits::new(&bytes(&numbers)))
    }

    const NONE: (u32, u32) = (0b0, 1);
    const ONE: (u32, u32) = (0b10, 2);
    const LONG_NONE: (u32, u32) = (0b110, 3);
    const AGAIN: (u32, u32) = (0b111, 3);

    #[test]
    fn a_table_with_runs_of_lengths_is_read() {
        for (run, len) in [([NONE, (0, 3)], 3), ([NONE, (7, 3)], 10), ([LONG_NONE, (0, 7)], 11), ([LONG_NONE, (127, 7)], 138)] {
            let codes = table(len + 2, &[ONE, run[0], run[1], ONE]).expect("reads");
            let packed = bytes(&[(0b0110, 4)]);
            let (mut bits, last) = (Bits::new(&packed), len as usize + 1);
            assert_eq!((codes.symbols(), [(); 4].map(|()| codes.next(&mut bits))), (last + 1, [0, last, last, 0]));
            assert!(!bits.failed());
        }
    }

    #[test]
    fn a_table_without_symbols_ends_after_their_number() {
        let one = [(1, 14), (19, 5)].into_iter().chain((0..19).map(|place| (u32::from(place == 18), 3))).chain([(0, 1)]);
        let both = bytes(&[(0, 14)].into_iter().chain(one).collect::<Vec<_>>());
        let mut bits = Bits::new(&both);
        assert_eq!([(); 2].map(|()| Codes::read(&mut bits).map(|codes| codes.symbols())), [Ok(0), Ok(1)]);
        assert_eq!(Codes::read(&mut Bits::new(&[0])).map(|codes| codes.symbols()), Err(DAMAGED), "ends in the number");
    }

    #[test]
    fn a_table_that_cannot_be_is_refused() {
        let refused = |symbols, coded: &[(u32, u32)]| assert_eq!(table(symbols, coded).map(|codes| codes.symbols()), Err(DAMAGED), "{coded:?}");
        // The bits past the end are the code of a run.
        refused(300, &[ONE, NONE, (0, 3)]);
        refused(4, &[AGAIN, (0, 2), ONE]);
        refused(6, &[NONE, (0, 3), AGAIN, (0, 2)]);
        // A run past the last symbol, and four codes of one bit.
        refused(2, &[ONE, NONE, (0, 3)]);
        refused(4, &[ONE, AGAIN, (0, 2)]);
        assert_eq!(Codes::read(&mut Bits::new(&bytes(&[(3, 14), (22, 5)]))).map(|codes| codes.symbols()), Err(DAMAGED));
        let halves = |last: &[u8]| Codes::new(&[&(1..=15).collect::<Vec<u8>>()[..], last].concat()).map(|codes| codes.symbols());
        assert_eq!((halves(&[16, 16]), halves(&[16, 16, 16])), (Ok(17), Err(DAMAGED)));
    }

    #[test]
    fn bits_that_are_no_code_fail() {
        let (one, none) = (Codes::new(&[0, 1]).expect("is a table"), Codes::new(&[]).expect("is a table"));
        for (codes, byte) in [(&one, 0x80), (&none, 0)] {
            let bytes = [byte; 9];
            let mut bits = Bits::new(&bytes);
            assert_eq!((codes.next(&mut bits), bits.failed()), (0, true));
        }
        let mut bits = Bits::new(&[0]);
        assert_eq!([(); 8].map(|()| one.next(&mut bits)), [1; 8]);
        assert!(!bits.failed());
        (0..99).for_each(|_| {
            one.next(&mut bits);
            assert!(bits.failed());
        });
    }
}
