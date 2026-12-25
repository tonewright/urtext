// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Holds this repository to the rules its sisters share.

use metronome::{House, Order};

const UNSAID: [&str; 15] = [
    "runtime/overtone", "overtone_", "overtone-", "fnv-hash", "Timbre", "Kuro", "kuro", "KURO", "Wuthering", "wuthering", "Zenless", "zenless", "ZENLESS",
    "Game/Aki", "Content/Aki",
];
const HOUSE: House = House { root: concat!(env!("CARGO_MANIFEST_DIR"), "/../.."), checks: "tools/checks", order: Order::Layers(&["base", "unreal"]), prefix: Some("urtext-"), unsaid: &UNSAID };

#[test]
fn the_repository_holds_its_rules() {
    HOUSE.hold();
}
