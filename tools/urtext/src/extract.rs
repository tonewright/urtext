// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::HashSet;
use std::fs::File;
use std::io::{Error, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use given::each;
use urtext_unreal::files::{safe_path, Ranges, Reader};
use urtext_unreal::{Game, ReadAt};

use crate::Done;

const PIECE: u64 = 64 << 20;

pub fn files<S: ReadAt>(game: &Game<S>, threads: usize, to: &Path) -> std::io::Result<Done> {
    let paths = game.files().in_disk_order();
    let made = Mutex::new(HashSet::new());
    let refused = each(&paths, threads, |(reader, held): &mut (Reader, Vec<u8>), path| {
        let written = safe_path(path).ok_or_else(|| "unsafe path, not written".to_string()).and_then(|inner| write(game, path, &to.join(inner), &made, reader, held));
        written.map_err(|why| eprintln!("{path}: {why}")).is_err()
    });
    Ok(Done { found: paths.len(), refused: refused.into_iter().filter(|refused| *refused).count() })
}

fn write<S: ReadAt>(game: &Game<S>, path: &str, at: &Path, made: &Mutex<HashSet<PathBuf>>, reader: &mut Reader, held: &mut Vec<u8>) -> Result<(), String> {
    let mut member = game.files().member(path, reader).map_err(|why| why.to_string())?.ok_or("file not found")?;
    let folder = at.parent().unwrap_or(at);
    let told = |why: Error| why.to_string();
    if !made.lock().expect("no worker panics").contains(folder) {
        std::fs::create_dir_all(folder).map_err(told)?;
        made.lock().expect("no worker panics").insert(folder.to_path_buf());
    }
    // The file is created once its first bytes are read, and removed if a later step fails, so a refused file leaves
    // nothing.
    let mut piece = |from: u64, held: &mut Vec<u8>| {
        member.range(from, (member.len() - from).min(PIECE) as usize, held).map_err(|why| why.to_string())?;
        Ok::<bool, String>(from + (held.len() as u64) < member.len())
    };
    let mut more = piece(0, held)?;
    let mut file = File::create(at).map_err(told)?;
    let (mut from, mut written) = (0, Ok(()));
    while written.is_ok() {
        written = file.write_all(held).map_err(told);
        from += held.len() as u64;
        if !more {
            break;
        }
        written = written.and_then(|()| piece(from, held)).map(|left| more = left);
    }
    drop(file);
    if written.is_err() {
        _ = std::fs::remove_file(at);
    }
    written
}
