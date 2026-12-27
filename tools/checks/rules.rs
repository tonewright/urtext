// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Checks this repository against the rules that its sister repositories share.

use metronome::{crates, sources, tonewright, Check};

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
const ORDER: [&str; 5] = ["crates/base", "crates/reading", "crates/unity", "crates/unreal", "tools"];

#[test]
fn the_repository_holds_its_rules() {
    Check::new(ROOT, "tools/checks")
        .rules(tonewright::rules("GPL-3.0-or-later"))
        .rule(crates::order(&ORDER))
        .rule(crates::alone("crates/base"))
        .rule(crates::apart(&["crates/unity", "crates/unreal"]))
        .rule(crates::named("", &["crates/base"]))
        .rule(crates::named("urtext-", &["crates/reading", "crates/unity", "crates/unreal"]))
        // The names of games a maintainer tests with, one a line. The repository itself names no game.
        .rule(sources::banned("unsaid", sources::words_in(format!("{ROOT}/local/unsaid.txt"))))
        .hold();
}
