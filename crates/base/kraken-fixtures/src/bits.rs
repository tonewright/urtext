// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

/// Bits written the highest first, into bytes in order.
#[derive(Default)]
pub(crate) struct High {
    bytes: Vec<u8>,
    held: u32,
}

impl High {
    pub(crate) fn put(&mut self, value: u32, count: u32) {
        for n in (0..count).rev() {
            if self.held == 0 {
                self.bytes.push(0);
            }
            *self.bytes.last_mut().expect("a byte") |= ((value >> n & 1) as u8) << (7 - self.held);
            self.held = (self.held + 1) % 8;
        }
    }

    pub(crate) fn bytes(self) -> Vec<u8> {
        self.bytes
    }
}

/// Two streams end to end, the second read backwards from the last byte.
pub(crate) fn facing(ahead: Vec<u8>, behind: Vec<u8>) -> Vec<u8> {
    ahead.into_iter().chain(behind.into_iter().rev()).collect()
}
