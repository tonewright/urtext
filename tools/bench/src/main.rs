// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Measures what Urtext's readers cost. Without arguments it reads files made in memory. With folders of paks or
//! containers it opens them, reads their files, textures or meshes, as `docs/BENCHMARKS.md` describes.

#![allow(unsafe_code)]

mod asked;
mod folder;
mod made;
mod meshes;
mod peak;

use asked::{Asked, Work};

const USAGE: &str = "usage: bench
       bench open|extract|textures|meshes|digest [options] <folder or @file>...

Without arguments it times files made in memory. With a folder it uses one thread unless `--threads` says more.

  --every <n>              read every nth package, sorted by path
  --passes <n>             how many times to repeat the work; default: 5
  --list <file>            write the paths of the packages read to this file, one per line";

fn main() {
    let words: Vec<String> = std::env::args().skip(1).collect();
    if words.is_empty() {
        return made::measure();
    }
    if matches!(&words[0][..], "help" | "--help" | "-h") {
        return println!("{USAGE}\n{}", given::OPTIONS);
    }
    let done = Asked::of(words).and_then(|asked| match asked.work {
        Work::Open => folder::open(&asked),
        Work::Extract | Work::Textures | Work::Meshes => folder::read(&asked),
        Work::Digest => folder::digest(&asked),
    });
    if let Err(why) = done {
        eprintln!("{why}\n\n{USAGE}\n{}", given::OPTIONS);
        std::process::exit(2);
    }
}

fn told(work: &str, mut times: Vec<f64>, held: &str) {
    let first = times[0];
    times.sort_by(f64::total_cmp);
    println!("{work}: median {:.1} ms, first {first:.1}, least {:.1}, most {:.1}; {held}; peak {}", times[times.len() / 2], times[0], times[times.len() - 1], peak::spelled());
}
