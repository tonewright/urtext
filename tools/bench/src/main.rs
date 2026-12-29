// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Measures what Urtext's readers cost. Without arguments it reads files made in memory. With folders of paks or
//! containers it opens them, or reads their files, textures, meshes or animations, as `docs/BENCHMARKS.md` describes.
//! With the folder of a Unity game it reads or indexes the assets.

#![allow(unsafe_code)]

mod animations;
mod asked;
mod folder;
mod made;
mod meshes;
mod peak;
mod unity;

use std::time::Instant;

use asked::{Asked, Work};

const USAGE: &str = "usage: bench
       bench open|extract|textures|meshes|animations|digest [options] <folder or @file>...
       bench unity materials|meshes|textures|animations|digest [--tables <file>] [--trees <file>] [--under <text>]
                   [--every <n>] [--list <file>] [--threads <n>] [--passes <n>] <folder of a Unity game>...
       bench index [--tables <file>] [--paths] [--threads <n>] [--passes <n>] <folder of a Unity game>...

Without arguments it times files made in memory. With a folder it uses one thread unless `--threads` says more.
`unity` and `index` take the tables of a game that scrambled its archives. `unity` reads the whole game for its type trees
first, untimed, and keeps them in the file `--trees` for the next run. `index --paths` also lists assets by path.

  --every <n>              read every nth package, sorted by path
  --passes <n>             how many times to repeat the work; default: 5, or 3 for `index`
  --list <file>            write the paths of the packages read to this file, one per line";

fn main() {
    let words: Vec<String> = std::env::args().skip(1).collect();
    if words.is_empty() {
        return made::measure();
    }
    if matches!(&words[0][..], "help" | "--help" | "-h") {
        return println!("{USAGE}\n{}", given::OPTIONS);
    }
    let done = match &words[0][..] {
        "index" => unity::index(words.into_iter().skip(1)),
        "unity" => unity::read_assets(words.into_iter().skip(1)),
        _ => unreal(words),
    };
    if let Err(why) = done {
        eprintln!("{why}\n\n{USAGE}\n{}", given::OPTIONS);
        std::process::exit(2);
    }
}

fn unreal(words: Vec<String>) -> Result<(), String> {
    let asked = Asked::of(words)?;
    match asked.work {
        Work::Open => folder::open(&asked),
        Work::Extract | Work::Textures | Work::Meshes | Work::Animations => folder::read(&asked),
        Work::Digest => folder::digest(&asked),
    }
}

fn passed(from: Instant) -> f64 {
    from.elapsed().as_secs_f64() * 1e3
}

// Sorts the times.
fn median(times: &mut [f64]) -> f64 {
    times.sort_by(f64::total_cmp);
    times[times.len() / 2]
}

fn told(work: &str, mut times: Vec<f64>, held: &str) {
    let (first, median) = (times[0], median(&mut times));
    println!("{work}: median {median:.1} ms, first {first:.1}, least {:.1}, most {:.1}; {held}; peak {}", times[0], times[times.len() - 1], peak::spelled());
}
