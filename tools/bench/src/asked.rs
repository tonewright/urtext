// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::path::PathBuf;

use given::{number, Given};

/// What a run does with a game's files.
pub enum Work {
    /// Opens the paks and containers they lie in.
    Open,
    /// Reads every file of the packages asked for.
    Extract,
    /// Takes each texture's levels out as the GPU reads them, over the packages that hold one.
    Textures,
    /// Reads both once, and prints a digest of what it got.
    Digest,
}

/// A run over a game's files, as the command line asks for it.
pub struct Asked {
    pub work: Work,
    pub given: Given,
    pub every: usize,
    pub passes: usize,
    pub list: Option<PathBuf>,
}

impl Asked {
    /// The run `words` ask for.
    pub fn of(words: Vec<String>) -> Result<Asked, String> {
        let mut words = words.into_iter();
        let work = match words.next().as_deref() {
            Some("open") => Work::Open,
            Some("extract") => Work::Extract,
            Some("textures") => Work::Textures,
            Some("digest") => Work::Digest,
            _ => return Err("say what to measure".into()),
        };
        let mut asked = Asked { work, given: Given::default(), every: 1, passes: 5, list: None };
        asked.given.threads = 1;
        while let Some(word) = words.next() {
            let mut value = || words.next().ok_or_else(|| format!("{word} takes a value"));
            match &*word {
                "--every" => asked.every = number(&value()?)?,
                "--passes" => asked.passes = number(&value()?)?,
                "--list" => asked.list = Some(value()?.into()),
                _ => asked.given.take(&word, &mut value)?,
            }
        }
        Ok(asked)
    }
}
