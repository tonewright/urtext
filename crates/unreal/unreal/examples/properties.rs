// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Prints what every object of every package states, read on every core:
//! `cargo run --release --example properties -- <folder of paks>`

mod folder;

use std::error::Error;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

use urtext_unreal::{Game, OnDisk, Refused, Worker};

fn main() -> Result<(), Box<dyn Error>> {
    let paks = std::env::args().nth(1).ok_or("give a folder of paks")?;
    let game = folder::open(&paks)?;
    let (packages, next) = (game.files().packages(), AtomicUsize::new(0));
    std::thread::scope(|threads| {
        for _ in 0..std::thread::available_parallelism().map_or(1, usize::from) {
            threads.spawn(|| {
                let mut worker = Worker::default(); // one a thread, kept from one package to the next
                while let Some(path) = packages.get(next.fetch_add(1, Relaxed)) {
                    match told(&game, path, &mut worker) {
                        Ok(text) => print!("{text}"),
                        Err(why) => eprintln!("{path}: {why}"),
                    }
                }
            });
        }
    });
    Ok(())
}

fn told(game: &Game<OnDisk>, path: &str, worker: &mut Worker) -> Result<String, Refused> {
    let mut text = String::new();
    let Some(opened) = game.package(path, worker)? else { return Ok(text) };
    let loaded = opened.load()?;
    for object in loaded.package.objects() {
        text += &format!("{path}: {} ({})\n", object.name(), object.class().unwrap_or("?"));
        match object.properties() {
            Ok(stated) => stated.iter().for_each(|property| text += &format!("  {} = {:?}\n", property.name, property.value)),
            // One object that is not read says nothing of the next.
            Err(why) => text += &format!("  {why}\n"),
        }
    }
    Ok(text)
}
