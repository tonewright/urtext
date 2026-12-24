// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What Urtext's readers cost. With no folder it measures files it makes in memory; with a folder of paks it opens them,
//! reads them or takes their textures out, as `docs/BENCHMARKS.md` says.

#![allow(unsafe_code)]

mod asked;
mod folder;
mod made;
mod peak;

use asked::{Asked, Work};

const USAGE: &str = "usage: bench
       bench open|extract|textures|digest [options] <folder of paks>...

  --keys <file>            a text holding the paks' keys, each 64 hex digits
  --under <text>           only the packages whose path holds this
  --every <n>              one package in n, in the order of their paths
  --threads <n>            how many threads read at once: 1
  --passes <n>             how many times the work is done: 5
  --list <file>            where the packages read are written, a path a line

  --pak-version <n>        the one version the paks state
  --bits-reordered         an entry's first word has its bits in another order
  --partly-encrypted       a byte after it says how much of the file is encrypted
  --size-first             an entry states its size before its offset
  --unstated <version>     the engine version of a package stating none
  --levels-flagged         a texture may state whether its levels hold their bytes
  --offsets-from-here      the offset past a pixel format counts from itself";

fn main() {
    let words: Vec<String> = std::env::args().skip(1).collect();
    if words.is_empty() {
        return made::measure();
    }
    let done = Asked::of(words).and_then(|asked| match asked.work {
        Work::Open => folder::open(&asked),
        Work::Extract | Work::Textures => folder::read(&asked),
        Work::Digest => folder::digest(&asked),
    });
    if let Err(why) = done {
        eprintln!("{why}\n\n{USAGE}");
        std::process::exit(2);
    }
}

fn told(work: &str, mut times: Vec<f64>, held: &str) {
    let first = times[0];
    times.sort_by(f64::total_cmp);
    println!("{work}: median {:.1} ms, first {first:.1}, least {:.1}, most {:.1}; {held}; peak {}", times[times.len() / 2], times[0], times[times.len() - 1], peak::spelled());
}
