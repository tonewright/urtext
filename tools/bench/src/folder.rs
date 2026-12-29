// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::time::Instant;

use given::{each, stem};
use urtext_unreal::{AnimSequence, Game, OnDisk, Refused, Texture, Worker};

use crate::animations::{animation, Stage};
use crate::asked::{Asked, Work};
use crate::meshes::{mesh, MESHES};
use crate::{passed, told};

pub fn open(asked: &Asked) -> Result<(), String> {
    let (mut times, mut held) = (Vec::new(), String::new());
    for _ in 0..asked.passes {
        let from = Instant::now();
        let (game, refused) = asked.given.open()?;
        times.push(passed(from));
        held = format!("{} files, {} containers not opened", game.files().paths().count(), refused.len());
    }
    told(&format!("open, {} threads", asked.given.threads), times, &held);
    Ok(())
}

// Opens the game, and says which paks and containers did not open.
fn opened(asked: &Asked) -> Result<Game<OnDisk>, String> {
    let (game, refused) = asked.given.open()?;
    refused.iter().for_each(|(name, why)| eprintln!("{name}: {why}"));
    Ok(game)
}

pub fn read(asked: &Asked) -> Result<(), String> {
    let game = opened(asked)?;
    let packages = packages(asked, &game)?;
    let files = files(&game, &packages);
    let threads = asked.given.threads;
    let (mut times, mut held) = (Vec::new(), String::new());
    for _ in 0..asked.passes {
        let from = Instant::now();
        // `None` for a package that holds nothing of the kind.
        let sizes: Vec<Result<Option<u64>, Refused>> = match asked.work {
            Work::Textures => each(&packages, threads, |worker, path| {
                let mut size = 0;
                texture(&game, worker, path, |level| size += level.len() as u64).map(|held| held.then_some(size))
            }),
            Work::Meshes => each(&packages, threads, |worker, path| {
                let mut size = 0;
                mesh(&game, worker, path, |vertices| size += vertices.size()).map(|held| held.then_some(size))
            }),
            Work::Animations => each(&packages, threads, |stage: &mut Stage, path| animation(&game, stage, path)),
            _ => each(&files, threads, |(worker, out): &mut (Worker, Vec<u8>), file| game.files().read(file, &mut worker.reader, out).map(|held| held.then_some(out.len() as u64))),
        };
        times.push(passed(from));
        let read = || sizes.iter().flatten().flatten();
        held = format!("{} read, {} not, {:.1} MB", read().count(), sizes.iter().filter(|size| size.is_err()).count(), read().sum::<u64>() as f64 / 1e6);
    }
    let work = match asked.work {
        Work::Textures => "textures",
        Work::Meshes => "meshes",
        Work::Animations => "animations",
        _ => "extract",
    };
    told(&format!("{work}, {threads} threads"), times, &held);
    Ok(())
}

pub fn digest(asked: &Asked) -> Result<(), String> {
    let game = opened(asked)?;
    let packages = packages(asked, &game)?;
    let (mut worker, mut out, mut whole, mut read) = (Worker::default(), Vec::new(), crc32fast::Hasher::new(), 0);
    let files = files(&game, &packages);
    for file in &files {
        if game.files().read(file, &mut worker.reader, &mut out) == Ok(true) {
            whole.update(&crc32fast::hash(&out).to_le_bytes());
            read += 1;
        }
    }
    println!("extract digest {:08x} over {read} of {} files", whole.finalize(), files.len());
    let (mut whole, mut textures, mut levels) = (crc32fast::Hasher::new(), 0, 0);
    for path in &packages {
        let held = texture(&game, &mut worker, path, |level| {
            whole.update(&crc32fast::hash(level).to_le_bytes());
            levels += 1;
        });
        textures += usize::from(held == Ok(true));
    }
    println!("texture digest {:08x} over {textures} textures, {levels} levels", whole.finalize());
    let (mut whole, mut meshes, mut lods) = (crc32fast::Hasher::new(), 0, 0);
    for path in &packages {
        let held = mesh(&game, &mut worker, path, |vertices| {
            whole.update(&vertices.digest().to_le_bytes());
            lods += 1;
        });
        meshes += usize::from(held == Ok(true));
    }
    println!("mesh digest {:08x} over {meshes} meshes, {lods} levels of detail", whole.finalize());
    Ok(())
}

fn packages(asked: &Asked, game: &Game<OnDisk>) -> Result<Vec<String>, String> {
    let files = game.files();
    let mut packages = files.packages();
    // A pak's package is a `.uasset` and a `.uexp`, and a container's is one file.
    let whole = |path: &str| files.holds(&beside(path, ".uexp"));
    if packages.iter().any(|path| whole(path)) {
        packages.retain(|path| whole(path));
    }
    packages.sort_unstable_by_key(|path| stem(path));
    let mut packages: Vec<String> = packages.into_iter().step_by(asked.every).map(String::from).collect();
    let classes = match asked.work {
        Work::Textures => Some(Texture::CLASSES),
        Work::Meshes => Some(MESHES),
        Work::Animations => Some(AnimSequence::CLASSES),
        _ => None,
    };
    if let Some(classes) = classes {
        // Only headers are read here, so that the data is not in the system's file cache before it is timed.
        let mut worker = Worker::default();
        packages.retain(|path| game.package(path, &mut worker).is_ok_and(|opened| opened.is_some_and(|opened| opened.header().exported(classes).is_some())));
    }
    if let Some(list) = &asked.list {
        let stems: Vec<&str> = packages.iter().map(|path| stem(path)).collect();
        std::fs::write(list, stems.join("\n")).map_err(|why| format!("the list: {why}"))?;
    }
    Ok(packages)
}

fn beside(path: &str, end: &str) -> String {
    format!("{}{end}", stem(path))
}

fn files(game: &Game<OnDisk>, packages: &[String]) -> Vec<String> {
    let each = |path: &String| [path.clone(), beside(path, ".uexp"), beside(path, ".ubulk")];
    packages.iter().flat_map(each).filter(|file| game.files().holds(file)).collect()
}

fn texture(game: &Game<OnDisk>, worker: &mut Worker, path: &str, mut level: impl FnMut(&[u8])) -> Result<bool, Refused> {
    let Some(opened) = game.package(path, worker)? else { return Ok(false) };
    if opened.header().exported(Texture::CLASSES).is_none() {
        return Ok(false);
    }
    let mut loaded = opened.load()?;
    let Some(texture) = loaded.package.find(Texture::read)? else { return Ok(false) };
    for held in &texture.levels {
        if let Ok(Some(bytes)) = loaded.streams.pixels(held) {
            level(bytes);
        }
    }
    Ok(true)
}
