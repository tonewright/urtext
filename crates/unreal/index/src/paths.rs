// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt;
use urtext_cursor::Refused;

const ROOT: &str = "../../../";
// A folder is told once and joined to each of its files, so an index makes more text than it holds. Real ones stay under
// ten times; without a bound a small file could ask for gigabytes.
const MOST: usize = 32;

/// Paths end to end in one string, each known by where it ends: a large game's index is mostly text.
#[derive(Default)]
pub struct Paths {
    text: String,
    ends: Vec<u32>,
    most: usize,
}

impl fmt::Debug for Paths {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Paths").field("len", &self.len()).finish_non_exhaustive()
    }
}

impl Paths {
    /// None yet, of an index of `size` bytes.
    pub fn of(size: usize) -> Paths {
        Paths { most: size.saturating_mul(MOST), ..Paths::default() }
    }

    /// Adds the path `folder` and `name` make; refused past 4 GB of text, or 32 times what its index is.
    pub fn push(&mut self, folder: &str, name: &str) -> Result<(), Refused> {
        if self.text.len() + folder.len() + name.len() > self.most {
            return Err(Refused::Layout("an index's paths"));
        }
        self.text.push_str(folder);
        self.text.push_str(name);
        self.ends.push(u32::try_from(self.text.len()).map_err(|_| Refused::Layout("an index's paths"))?);
        Ok(())
    }

    /// Path `n`; empty for a number past them.
    pub fn get(&self, n: usize) -> &str {
        let end = |n: usize| self.ends.get(n).map_or(self.text.len(), |&end| end as usize);
        &self.text[if n == 0 { 0 } else { end(n - 1) }..end(n)]
    }

    /// Every path, in the order they were added.
    pub fn iter(&self) -> impl Iterator<Item = &str> + '_ {
        (0..self.ends.len()).map(|n| self.get(n))
    }

    /// How many are held.
    pub fn len(&self) -> usize {
        self.ends.len()
    }

    /// Whether none is.
    pub fn is_empty(&self) -> bool {
        self.ends.is_empty()
    }

    /// Gives back the room no path takes.
    pub fn shrink(&mut self) {
        self.text.shrink_to_fit();
        self.ends.shrink_to_fit();
    }
}

/// The folder an index's paths lie under, its `/` ending it, from the root every container mounts at; none where `stated`
/// is no mount point, as a wrong key leaves it.
pub fn mount_point(stated: &str) -> Option<String> {
    if !stated.starts_with("../") {
        return None;
    }
    let mut mount = stated.to_string();
    if !mount.ends_with('/') {
        mount.push('/');
    }
    Some(mount.strip_prefix(ROOT).map_or(mount.clone(), String::from))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_index_holds_no_more_text_than_its_size_could_tell() {
        let (mut paths, folder) = (Paths::of(10), "Game/Hats/".repeat(10));
        assert_eq!([0; 4].map(|_| paths.push(&folder, "a").is_ok()), [true, true, true, false]);
        assert_eq!((paths.len(), paths.get(2)), (3, &format!("{folder}a")[..]));
    }

    #[test]
    fn a_mount_point_is_a_folder_from_the_root_and_what_is_none_is_told() {
        let cases = [("../../../", Some("")), ("../../..", Some("")), ("../../../Game/Content", Some("Game/Content/")), ("../../Mods/", Some("../../Mods/")), ("Game/", None), ("", None)];
        for (stated, mount) in cases {
            assert_eq!(mount_point(stated).as_deref(), mount, "{stated}");
        }
    }
}
