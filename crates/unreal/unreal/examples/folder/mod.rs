// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::error::Error;
use std::path::Path;

use urtext_unreal::{archives, is_archive, All, Departures, Game, Keys, Mappings, Mounted, OnDisk, PakDepartures, Refused};

/// Opens the game whose paks and IoStore containers are in `folder`. The environment variable `URTEXT_KEYS` may hold
/// its keys, separated by spaces, and `URTEXT_USMAP` the path of its mappings.
pub fn open(folder: &str) -> Result<Game<OnDisk>, Box<dyn Error>> {
    let keys = Keys::in_text(&std::env::var("URTEXT_KEYS").unwrap_or_default())?;
    let mut files = Vec::new();
    for entry in Path::new(folder).read_dir()? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if is_archive(&name) {
            files.push((name, OnDisk::open(&entry.path())?));
        }
    }
    let mut mounted = Mounted::default();
    for archive in archives(files) {
        match archive.open(&keys, PakDepartures::STOCK, &All) {
            Ok(()) => mounted.mount(archive),
            // A game may ship paks before it releases their key.
            Err(why @ Refused::NoKey(_)) => eprintln!("{} is left out: {why}", archive.name()),
            Err(why) => return Err(format!("{}: {why}", archive.name()).into()),
        }
    }
    let game = Game::new(mounted, Departures::STOCK);
    Ok(match std::env::var_os("URTEXT_USMAP") {
        Some(usmap) => game.with_mappings(Mappings::read(&std::fs::read(usmap)?)?),
        None => game,
    })
}
