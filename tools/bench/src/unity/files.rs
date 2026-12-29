// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::HashMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use given::{in_turn, number};
use urtext_unity::{Game, Handles, Indexer, OnDisk, Page, ReadAt, Refused, ScrambleTables, Wanted, Worker};

// Two for each of 32 threads.
const HANDLES: usize = 64;

/// A file of a game, and its size in bytes.
pub type File = (PathBuf, u64);

/// The folders of a Unity game that a command line names, and how its files are read.
pub struct Given {
    pub threads: usize,
    pub passes: usize,
    folders: Vec<PathBuf>,
    tables: Option<ScrambleTables>,
}

impl Given {
    /// Reads a command line. `more` takes an option that only one command has, and returns `false` for one it does not know.
    pub fn of(mut words: impl Iterator<Item = String>, passes: usize, mut more: impl FnMut(&str, &mut dyn FnMut() -> Result<String, String>) -> Result<bool, String>) -> Result<Given, String> {
        let mut given = Given { threads: 1, passes, folders: Vec::new(), tables: None };
        while let Some(word) = words.next() {
            let mut value = || words.next().ok_or_else(|| format!("{word} takes a value"));
            match &*word {
                "--tables" => given.tables = Some(tables(&value()?)?),
                "--threads" => given.threads = number(&value()?)?,
                "--passes" => given.passes = number(&value()?)?,
                option if option.starts_with('-') => {
                    if !more(option, &mut value)? {
                        return Err(format!("{option} is not an option of this command"));
                    }
                }
                folder => given.folders.push(folder.into()),
            }
        }
        if given.folders.is_empty() { Err("name the folders of a Unity game".into()) } else { Ok(given) }
    }

    /// Returns every file in the folders and those below them, in the order of their paths.
    pub fn files(&self) -> Result<Vec<File>, String> {
        let mut files = Vec::new();
        for folder in &self.folders {
            walk(folder, &mut files).map_err(|why| format!("{}: {why}", folder.display()))?;
        }
        files.sort();
        Ok(files)
    }

    pub fn indexer(&self, wanted: Wanted) -> Indexer {
        let indexer = Indexer::new(wanted);
        if let Some(tables) = &self.tables { indexer.with_tables(tables.clone()) } else { indexer }
    }
}

fn tables(path: &str) -> Result<ScrambleTables, String> {
    let text = std::fs::read_to_string(path).map_err(|why| format!("the tables: {why}"))?;
    text.parse().map_err(|why| format!("the tables: {why}"))
}

fn walk(folder: &Path, out: &mut Vec<File>) -> std::io::Result<()> {
    for entry in std::fs::read_dir(folder)? {
        let (entry, held) = entry.and_then(|entry| Ok((entry.path(), entry.metadata()?)))?;
        if held.is_dir() { walk(&entry, out)? } else { out.push((entry, held.len())) }
    }
    Ok(())
}

/// Returns the files whose pages are given, each unopened.
pub fn closed<P>(files: &[File], pages: Vec<(usize, P)>) -> Vec<(OnDisk, P)> {
    let handles = Handles::at_most(HANDLES);
    pages.into_iter().map(|(file, page)| (OnDisk::closed(&files[file].0, files[file].1, &handles), page)).collect()
}

/// Indexes the files. The numbers are those of the files whose pages the game holds.
pub fn read(indexer: Indexer, files: &[File], threads: usize) -> Result<(Vec<usize>, Game<OnDisk>), String> {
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

/// Reads the page of each file that `order` numbers, but for those that hold nothing of the engine's.
pub fn pages(indexer: &Indexer, files: &[File], order: &[usize], threads: usize) -> Result<Vec<(usize, Page)>, String> {
    let mut pages = Vec::new();
    in_turn(order, threads, |_| 0, |worker: &mut Worker, &file| page(indexer, &files[file], worker).map(|page| page.map(|page| (file, page))), |page| {
        pages.extend(page?);
        Ok::<(), String>(())
    })?;
    Ok(pages)
}

fn page(indexer: &Indexer, (path, size): &File, worker: &mut Worker) -> Result<Option<Page>, String> {
    let told = |why: &dyn std::fmt::Display| format!("{}: {why}", path.display());
    let source = OnDisk::open(path).map_err(|why| told(&why))?;
    match indexer.page(&path.file_name().unwrap_or_default().to_string_lossy(), &source, worker) {
        Ok(page) if source.len() == *size => Ok(Some(page)),
        Ok(_) => Err(told(&"it is being written")),
        Err(Refused::Magic) => Ok(None),
        Err(why @ Refused::NoKey(_)) => Err(told(&why)),
        Err(why) => {
            eprintln!("{}", told(&why));
            Ok(None)
        }
    }
}
