// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::path::PathBuf;
use urtext_packages::Departures;
use urtext_pak::Keys;

/// What a run does with a folder's paks.
pub enum Work {
    /// Opens them.
    Open,
    /// Reads every file of the packages asked for.
    Extract,
    /// Takes each texture's levels out as the GPU reads them, over the packages that hold one.
    Textures,
    /// Reads both once, and prints a digest of what it got.
    Digest,
}

/// A run over a folder's paks, as the command line asks for it.
pub struct Asked {
    pub work: Work,
    pub folders: Vec<PathBuf>,
    pub keys: Keys,
    pub under: String,
    pub every: usize,
    pub threads: usize,
    pub passes: usize,
    pub list: Option<PathBuf>,
    pub paks: urtext_pak::Departures,
    pub departures: Departures,
}

impl Asked {
    /// The run `words` ask for, its keys read.
    pub fn of(words: Vec<String>) -> Result<Asked, String> {
        let mut words = words.into_iter();
        let work = match words.next().as_deref() {
            Some("open") => Work::Open,
            Some("extract") => Work::Extract,
            Some("textures") => Work::Textures,
            Some("digest") => Work::Digest,
            _ => return Err("say what to measure".into()),
        };
        let (keys, departures) = (Keys::default(), Departures::default());
        let mut asked = Asked { work, folders: Vec::new(), keys, under: String::new(), every: 1, threads: 1, passes: 5, list: None, paks: Default::default(), departures };
        while let Some(word) = words.next() {
            let mut value = || words.next().ok_or_else(|| format!("{word} takes a value"));
            match &*word {
                "--keys" => asked.keys = keys_in(&value()?)?,
                "--under" => asked.under = value()?,
                "--every" => asked.every = number(&value()?)?,
                "--threads" => asked.threads = number(&value()?)?,
                "--passes" => asked.passes = number(&value()?)?,
                "--list" => asked.list = Some(value()?.into()),
                "--pak-version" => asked.paks.version = Some(number(&value()?)? as u32),
                "--bits-reordered" => asked.paks.bits_reordered = true,
                "--partly-encrypted" => asked.paks.partly_encrypted = true,
                "--size-first" => asked.paks.size_first = true,
                "--unstated" => asked.departures.unstated = Some(number(&value()?)? as i32),
                "--levels-flagged" => asked.departures.levels_flagged = true,
                "--offsets-from-here" => asked.departures.offsets_from_here = true,
                flag if flag.starts_with("--") => return Err(format!("{flag} is not known")),
                folder => asked.folders.push(folder.into()),
            }
        }
        match asked.folders.is_empty() {
            true => Err("name a folder of paks".into()),
            false => Ok(asked),
        }
    }
}

fn number(text: &str) -> Result<usize, String> {
    text.parse().ok().filter(|&n| n > 0).ok_or_else(|| format!("{text} is no number from 1"))
}

fn keys_in(file: &str) -> Result<Keys, String> {
    let text = std::fs::read_to_string(file).map_err(|why| format!("the keys: {why}"))?;
    let runs = text.split(|c: char| !c.is_ascii_hexdigit()).filter(|run| run.len() == 64);
    let byte = |run: &str, at: usize| u8::from_str_radix(&run[2 * at..2 * at + 2], 16).expect("two hex digits");
    Ok(runs.map(|run| std::array::from_fn(|at| byte(run, at))).collect())
}
