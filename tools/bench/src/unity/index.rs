// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::time::Instant;

use urtext_unity::{Page, Refused, Trees, Wanted, Worker};

use super::files::{closed, read, Given};
use crate::{passed, told};

// Materials, textures, meshes, text, animations, sounds, avatars, controllers and sprites.
const CLASSES: [i32; 9] = [21, 28, 43, 49, 74, 83, 90, 91, 213];
const OPENED: usize = 2000;

/// Times the index of a Unity game: reading it from the game's files, opening it again from its saved form, and opening
/// the files that some of the assets lie in.
pub fn index(words: impl Iterator<Item = String>) -> Result<(), String> {
    let mut paths = false;
    let given = Given::of(words, 3, |option, _| {
        paths |= option == "--paths";
        Ok(option == "--paths")
    })?;
    let files = given.files()?;
    let indexer = || given.indexer(if paths { Wanted::new(CLASSES).with_paths() } else { Wanted::new(CLASSES) });
    let (mut times, mut held) = (Vec::new(), None);
    for _ in 0..given.passes {
        // The last one is gone before another is made, so that the peak is of one.
        drop(held.take());
        let from = Instant::now();
        held = Some(read(indexer(), &files, given.threads)?);
        times.push(passed(from));
    }
    let (names, game) = held.ok_or("no pass to time")?;
    let pages: Vec<&[u8]> = game.catalogue().pages().iter().map(Page::bytes).collect();
    let size = pages.iter().map(|page| page.len()).sum::<usize>() as f64 / 1e6;
    told(&format!("index, {} threads", given.threads), times, &format!("{} assets, {size:.1} MB saved", game.catalogue().len()));

    let (trees, mut times) = (game.trees().bytes(), Vec::new());
    for _ in 0..given.passes {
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
