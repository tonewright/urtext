// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::path::PathBuf;

use given::{number, Given};

pub enum Work {
    Open,
    Extract,
    Textures,
    Meshes,
    Animations,
    Digest,
}

pub struct Asked {
    pub work: Work,
    pub given: Given,
    pub every: usize,
    pub passes: usize,
    pub list: Option<PathBuf>,
}

impl Asked {
    pub fn of(words: Vec<String>) -> Result<Asked, String> {
        let mut words = words.into_iter();
        let work = match words.next().as_deref() {
            Some("open") => Work::Open,
            Some("extract") => Work::Extract,
            Some("textures") => Work::Textures,
            Some("meshes") => Work::Meshes,
            Some("animations") => Work::Animations,
            Some("digest") => Work::Digest,
            _ => return Err("give a command: open, extract, textures, meshes, animations or digest".into()),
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
