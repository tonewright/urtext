// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Lists, takes out and shows what a game's files hold, as their engine wrote them. It is made on `urtext-unreal` alone,
//! as any tool may be.

mod extract;
mod json;
mod show;

use std::io::{BufWriter, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use given::{Given, OPTIONS};

const COMMANDS: &str = "list, extract or show";
const USAGE: &str = "usage: urtext <command> [options] <folder or @file>...

  list                     the path of every file, one a line
  extract --to <folder>    writes each file there, at its path, over what is there
  show                     what each package holds, an object of JSON a line
  help                     this
  version                  the version of this program

Options:";

// What a command came to: how many files it found, and how many of them it could not read.
struct Done {
    found: usize,
    refused: usize,
}

fn main() -> ExitCode {
    let mut words = std::env::args().skip(1).peekable();
    match words.peek().map(String::as_str) {
        Some("help" | "--help" | "-h") => return said(&format!("{USAGE}\n{OPTIONS}")),
        Some("version" | "--version" | "-V") => return said(concat!("urtext ", env!("CARGO_PKG_VERSION"))),
        _ => {}
    }
    match run(words) {
        Ok(Done { refused: 0, .. }) => ExitCode::SUCCESS,
        Ok(_) => ExitCode::FAILURE,
        Err(why) => {
            eprintln!("{why}");
            ExitCode::from(2)
        }
    }
}

fn said(text: &str) -> ExitCode {
    // Whoever reads it may have seen enough.
    _ = writeln!(std::io::stdout(), "{text}");
    ExitCode::SUCCESS
}

fn run(mut words: impl Iterator<Item = String>) -> Result<Done, String> {
    let command = words.next().unwrap_or_default();
    if !["list", "extract", "show"].contains(&&command[..]) {
        let why = if command.is_empty() { "say what to do".to_string() } else { format!("{command} is no command") };
        return Err(format!("{why}: {COMMANDS}; `urtext help` says more"));
    }
    let (mut given, mut to) = (Given::default(), None);
    while let Some(word) = words.next() {
        let mut value = || words.next().ok_or_else(|| format!("{word} takes a value"));
        match (&command[..], &word[..]) {
            ("extract", "--to") => to = Some(PathBuf::from(value()?)),
            _ => given.take(&word, &mut value)?,
        }
    }
    if command == "extract" && to.is_none() {
        return Err("--to names the folder to write in".into());
    }
    let (game, unopened) = given.open()?;
    for (name, why) in &unopened {
        eprintln!("{name}: {why}");
    }
    let mut out = BufWriter::new(std::io::stdout().lock());
    let done = match (&command[..], &to) {
        ("extract", Some(to)) => extract::files(&game, given.threads, to),
        ("show", _) => show::packages(&game, given.threads, &mut out),
        _ => list(&game, &mut out),
    };
    let mut done = done.and_then(|done| out.flush().map(|()| done)).or_else(|why| match why.kind() {
        // Whoever read it has seen enough.
        std::io::ErrorKind::BrokenPipe => Ok(Done { found: 1, refused: 0 }),
        _ => Err(why.to_string()),
    })?;
    if done.found == 0 && unopened.is_empty() {
        eprintln!("no file there is one asked for");
        done.refused += 1;
    }
    done.refused += unopened.len();
    Ok(done)
}

fn list<S: urtext_unreal::ReadAt>(game: &urtext_unreal::Game<S>, out: &mut impl Write) -> std::io::Result<Done> {
    let mut paths: Vec<&str> = game.files().paths().collect();
    paths.sort_unstable();
    for path in &paths {
        writeln!(out, "{path}")?;
    }
    Ok(Done { found: paths.len(), refused: 0 })
}
