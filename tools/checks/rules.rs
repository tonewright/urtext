// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Holds this repository to the rules its sisters share.

use metronome::{House, Order};

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

#[test]
fn the_repository_holds_its_rules() {
    // The games a maintainer measures over, a word a line: kept out of the repository, as naming them here would.
    let unsaid = std::fs::read_to_string(format!("{ROOT}/local/unsaid.txt")).unwrap_or_default();
    let unsaid: Vec<&str> = unsaid.lines().filter(|word| !word.is_empty()).collect();
    House { root: ROOT, checks: "tools/checks", order: Order::Layers(&["base", "unreal"]), prefix: Some("urtext-"), unsaid: &unsaid }.hold();
}
