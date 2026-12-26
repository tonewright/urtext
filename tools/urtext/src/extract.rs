// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::HashSet;
use std::fs::File;
use std::io::{Error, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use given::each;
use urtext_unreal::files::{Ranges, Reader};
use urtext_unreal::{Game, ReadAt};

use crate::Done;

// The most of a file held at once: whole, all but the largest.
const PIECE: u64 = 64 << 20;

/// Writes every file of `game` under `to`, on `threads` threads.
pub fn files<S: ReadAt>(game: &Game<S>, threads: usize, to: &Path) -> std::io::Result<Done> {
    let paths = game.files().in_disk_order();
    let made = Mutex::new(HashSet::new());
    let refused = each(&paths, threads, |(reader, held): &mut (Reader, Vec<u8>), path| {
        let written = safe(path).ok_or_else(|| "its path leaves the folder".to_string()).and_then(|inner| write(game, path, &to.join(inner), &made, reader, held));
        written.map_err(|why| eprintln!("{path}: {why}")).is_err()
    });
    Ok(Done { found: paths.len(), refused: refused.into_iter().filter(|refused| *refused).count() })
}

fn write<S: ReadAt>(game: &Game<S>, path: &str, at: &Path, made: &Mutex<HashSet<PathBuf>>, reader: &mut Reader, held: &mut Vec<u8>) -> Result<(), String> {
    let mut member = game.files().member(path, reader).map_err(|why| why.to_string())?.ok_or("it is not there")?;
    let folder = at.parent().unwrap_or(at);
    let told = |why: Error| why.to_string();
    if !made.lock().expect("no worker panics").contains(folder) {
        std::fs::create_dir_all(folder).map_err(told)?;
        made.lock().expect("no worker panics").insert(folder.to_path_buf());
    }
    // Made once its first bytes are read, and taken away where the rest are not: one that is refused leaves none.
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

// `path` as one that stays under a folder on every system; none where it is not. A pak's paths are its maker's word.
fn safe(path: &str) -> Option<PathBuf> {
    // A system may drop a dot or a space at a name's end, and take these names for a device, whatever follows a dot.
    let device = |part: &str| {
        let name = part.split('.').next().unwrap_or(part).trim_end().to_ascii_lowercase();
        let numbered = |kind: &str| name.strip_prefix(kind).is_some_and(|n| n.chars().count() == 1 && n.contains(|n: char| n.is_ascii_digit() || "¹²³".contains(n)));
        ["con", "prn", "aux", "nul", "conin$", "conout$"].contains(&&name[..]) || numbered("com") || numbered("lpt")
    };
    let plain = |part: &str| !part.is_empty() && !part.ends_with(['.', ' ']) && !part.contains(|c: char| c < ' ' || "\\:*?\"<>|".contains(c)) && !device(part);
    path.split('/').all(plain).then(|| path.split('/').collect())
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_path_that_would_leave_the_folder_it_is_written_in_is_no_path() {
        assert_eq!(super::safe("Game/Content/a.uasset"), Some(["Game", "Content", "a.uasset"].iter().collect()));
        assert!(["Game/.a", "com/console", "a/null.b", "a/com10"].iter().all(|path| super::safe(path).is_some()));
        for path in ["../a", "Game/../../a", "/etc/a", "C:/a", "Game/a:b", "Game\\..\\a", "Game//a", "./a", "", "a/NUL", "aux/a", "a/Com1.uasset", "a/con .txt", "a/b.", "a/b ", "a/b\n", "a/b?"] {
            assert_eq!(super::safe(path), None, "{path}");
        }
    }
}
