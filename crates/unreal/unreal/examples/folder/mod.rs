// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::error::Error;
use std::path::Path;

use urtext_unreal::{archives, All, Departures, Game, Key, Keys, Mappings, Mounted, OnDisk, PakDepartures, Refused};

/// Opens the game whose paks and IoStore containers are in `folder`. The environment variable `URTEXT_KEYS` may hold
/// its keys, separated by spaces, and `URTEXT_USMAP` the path of its mappings.
pub fn open(folder: &str) -> Result<Game<OnDisk>, Box<dyn Error>> {
    let keys: Keys = std::env::var("URTEXT_KEYS").unwrap_or_default().split_whitespace().map(str::parse::<Key>).collect::<Result<_, _>>()?;
    let mut files = Vec::new();
    for entry in Path::new(folder).read_dir()? {
        let path = entry?.path();
        if path.is_file() {
            files.push((path.file_name().unwrap_or_default().to_string_lossy().into_owned(), OnDisk::open(&path)?));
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
