// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::HashMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use given::number;
use urtext_unity::{Game, Handles, Indexer, OnDisk, Page, ReadAt, Refused, ScrambleTables, Trees, Wanted, Worker};

use crate::{passed, told};

// Materials, textures, meshes, text, animations, sounds, avatars, controllers and sprites.
const CLASSES: [i32; 9] = [21, 28, 43, 49, 74, 83, 90, 91, 213];
const OPENED: usize = 2000;
// Two for each of 32 threads.
const HANDLES: usize = 64;

struct Asked {
    folders: Vec<PathBuf>,
    tables: Option<ScrambleTables>,
    paths: bool,
    threads: usize,
    passes: usize,
}

/// Times the index of a Unity game: reading it from the game's files, opening it again from its saved form, and opening
/// the files that some of the assets lie in.
pub fn index(words: impl Iterator<Item = String>) -> Result<(), String> {
    let asked = asked(words)?;
    let mut files = Vec::new();
    for folder in &asked.folders {
        walk(folder, &mut files).map_err(|why| format!("{}: {why}", folder.display()))?;
    }
    let wanted = || if asked.paths { Wanted::new(CLASSES).with_paths() } else { Wanted::new(CLASSES) };
    let indexer = || indexer(wanted(), asked.tables.as_ref());
    let (mut times, mut held) = (Vec::new(), None);
    for _ in 0..asked.passes {
        // The last one is gone before another is made, so that the peak is of one.
        drop(held.take());
        let from = Instant::now();
        held = Some(read(indexer(), &files, asked.threads)?);
        times.push(passed(from));
    }
    let (names, game) = held.ok_or("no pass to time")?;
    let pages: Vec<&[u8]> = game.catalogue().pages().iter().map(Page::bytes).collect();
    let size = pages.iter().map(|page| page.len()).sum::<u64>() as f64 / 1e6;
    told(&format!("index, {} threads", asked.threads), times, &format!("{} assets, {size:.1} MB saved", game.catalogue().len()));

    let (trees, mut times) = (game.trees().bytes(), Vec::new());
    for _ in 0..asked.passes {
        let from = Instant::now();
        let pages = names.iter().zip(&pages).map(|(&file, &page)| Ok((file, Page::saved(page)?))).collect::<Result<_, Refused>>();
        let again = pages.and_then(|pages| indexer().with_trees(Trees::saved(&trees)?).game(closed(&files, pages))).map_err(|why| why.to_string())?;
        times.push(passed(from));
        assert_eq!(again.catalogue().len(), game.catalogue().len());
    }
    told("open the saved index, 1 thread", times, "from memory");

    let (mut worker, mut times, catalogue) = (Worker::default(), Vec::new(), game.catalogue());
    for asset in (0..catalogue.len()).step_by(catalogue.len() / OPENED + 1).filter_map(|n| catalogue.asset(n)) {
        let from = Instant::now();
        let opened = game.open(asset.file, &mut worker).map_err(|why| why.to_string())?;
        times.push(passed(from));
        assert!(opened.file().find(asset.id).is_some());
    }
    if !times.is_empty() {
        told("open an asset's file", times, "spread over the game");
    }
    Ok(())
}

fn asked(mut words: impl Iterator<Item = String>) -> Result<Asked, String> {
    let mut asked = Asked { folders: Vec::new(), tables: None, paths: false, threads: 1, passes: 3 };
    while let Some(word) = words.next() {
        let mut value = || words.next().ok_or_else(|| format!("{word} takes a value"));
        match &*word {
            "--tables" => asked.tables = Some(tables(&value()?)?),
            "--paths" => asked.paths = true,
            "--threads" => asked.threads = number(&value()?)?,
            "--passes" => asked.passes = number(&value()?)?,
            option if option.starts_with('-') => return Err(format!("{option} is not an option of index")),
            folder => asked.folders.push(folder.into()),
        }
    }
    if asked.folders.is_empty() { Err("name the folders of a Unity game".into()) } else { Ok(asked) }
}

/// Reads the tables in the file at `path`.
pub fn tables(path: &str) -> Result<ScrambleTables, String> {
    let text = std::fs::read_to_string(path).map_err(|why| format!("the tables: {why}"))?;
    text.parse().map_err(|why| format!("the tables: {why}"))
}

pub fn indexer(wanted: Wanted, tables: Option<&ScrambleTables>) -> Indexer {
    let indexer = Indexer::new(wanted);
    if let Some(tables) = tables { indexer.with_tables(tables.clone()) } else { indexer }
}

pub fn walk(folder: &Path, out: &mut Vec<(PathBuf, u64)>) -> std::io::Result<()> {
    for entry in std::fs::read_dir(folder)? {
        let (entry, held) = entry.and_then(|entry| Ok((entry.path(), entry.metadata()?)))?;
        if held.is_dir() { walk(&entry, out)? } else { out.push((entry, held.len())) }
    }
    Ok(())
}

/// Returns the files whose pages are given, each unopened.
pub fn closed<P>(files: &[(PathBuf, u64)], pages: Vec<(usize, P)>) -> Vec<(OnDisk, P)> {
    let handles = Handles::at_most(HANDLES);
    pages.into_iter().map(|(file, page)| (OnDisk::closed(files[file].0.clone(), files[file].1, &handles), page)).collect()
}

// The numbers are those of the files whose pages the game holds.
pub fn read(indexer: Indexer, files: &[(PathBuf, u64)], threads: usize) -> Result<(Vec<usize>, Game<OnDisk>), String> {
    let kind = |file: &usize| files[*file].0.extension().map(OsString::from);
    let mut kinds = HashMap::new();
    (0..files.len()).for_each(|file| *kinds.entry(kind(&file)).or_insert(0) += 1);
    // A game with stripped files keeps the type trees in a few others.
    let mut order: Vec<usize> = (0..files.len()).collect();
    order.sort_by_cached_key(|file| kinds[&kind(file)]);
    let mut pages = pages(&indexer, files, &order, threads)?;
    let stale: Vec<usize> = pages.extract_if(.., |(_, page)| !indexer.is_current(page)).map(|(file, _)| file).collect();
    pages.extend(self::pages(&indexer, files, &stale, threads)?);
    pages.sort_by_key(|&(file, _)| file);
    let names = pages.iter().map(|&(file, _)| file).collect();
    let game = indexer.game(closed(files, pages));
    Ok((names, game.map_err(|why| why.to_string())?))
}

pub fn pages(indexer: &Indexer, files: &[(PathBuf, u64)], order: &[usize], threads: usize) -> Result<Vec<(usize, Page)>, String> {
    let next = AtomicUsize::new(0);
    let work = || {
        let (mut worker, mut pages) = (Worker::default(), Vec::new());
        while let Some(&file) = order.get(next.fetch_add(1, Ordering::Relaxed)) {
            let path = &files[file].0;
            let source = OnDisk::open(path).map_err(|why| format!("{}: {why}", path.display()))?;
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            match indexer.page(&name, &source, &mut worker) {
                Ok(page) if source.len() == files[file].1 => pages.push((file, page)),
                Err(Refused::Magic) => {}
                Ok(_) => return Err(format!("{}: it is being written", path.display())),
                Err(why @ Refused::NoKey(_)) => return Err(format!("{}: {why}", path.display())),
                Err(why) => eprintln!("{}: {why}", path.display()),
            }
        }
        Ok(pages)
    };
    std::thread::scope(|scope| {
        let threads: Vec<_> = (0..threads.max(1)).map(|_| scope.spawn(work)).collect();
        threads.into_iter().try_fold(Vec::new(), |mut all, thread| {
            all.extend(thread.join().expect("does not panic")?);
            Ok(all)
        })
    })
}
