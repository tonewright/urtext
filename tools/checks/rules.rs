// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Checks this repository against the rules that its sister repositories share.

use metronome::{House, Order};

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

#[test]
fn the_repository_holds_its_rules() {
    // The names of games a maintainer tests with, one a line. The repository itself names no game.
    let unsaid = std::fs::read_to_string(format!("{ROOT}/local/unsaid.txt")).unwrap_or_default();
    let unsaid: Vec<&str> = unsaid.lines().filter(|word| !word.is_empty()).collect();
    House { root: ROOT, checks: "tools/checks", order: Order::Apart { layers: &["base", "reading"], apart: &["unity", "unreal"] }, prefix: Some("urtext-"), unsaid: &unsaid }.hold();
}
