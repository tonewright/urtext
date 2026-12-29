// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use urtext_unreal_fixtures::{scripts, Engine};

use super::*;

mod bundle;
mod nameless;
mod package;
mod properties;

fn scripts_of(engine: Engine, objects: &[&'static str]) -> Scripts {
    let (five, names, load) = scripts(objects);
    if engine == Engine::Four { Scripts::read_apart(&names, &load) } else { Scripts::read(&five) }.expect("reads")
}

static DEPARTING: Departures = Departures { unstated: Some(522), offsets_from_here: true, ..Departures::STOCK };
