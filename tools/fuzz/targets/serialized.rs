// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

#![no_main]

libfuzzer_sys::fuzz_target!(|bytes: &[u8]| { spoilt::serialized(bytes); });
