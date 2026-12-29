// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt;
use urtext_cursor::Refused;

const ROOT: &str = "../../../";
// A folder's name is stated once and repeated in the path of each of its files, so the paths take more text than the
// index. Real indexes stay under ten times their size; without a limit a small file could ask for gigabytes.
const MOST: usize = 32;

/// A list of paths, kept end to end in one string to save memory.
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
    /// Creates an empty list for an index of `size` bytes, which limits how much text [`Paths::push`] accepts.
    pub fn of(size: usize) -> Paths {
        Paths { most: size.saturating_mul(MOST), ..Paths::default() }
    }

    /// Adds the path `folder` and `name` make. Fails with [`Refused::Malformed`] past 32 times the index's size, or 4 GB.
    pub fn push(&mut self, folder: &str, name: &str) -> Result<(), Refused> {
        if self.text.len() + folder.len() + name.len() > self.most {
            return Err(Refused::Malformed("an index's paths"));
        }
        self.text.push_str(folder);
        self.text.push_str(name);
        self.ends.push(u32::try_from(self.text.len()).map_err(|_| Refused::Malformed("an index's paths"))?);
        Ok(())
    }

    /// Returns path `n`, or an empty string if there is no such path.
    pub fn get(&self, n: usize) -> &str {
        let end = |n: usize| self.ends.get(n).map_or(self.text.len(), |&end| end as usize);
        &self.text[if n == 0 { 0 } else { end(n - 1) }..end(n)]
    }

    /// Returns every path, in the order they were added.
    pub fn iter(&self) -> impl Iterator<Item = &str> + '_ {
        (0..self.ends.len()).map(|n| self.get(n))
    }

    /// The number of paths.
    pub fn len(&self) -> usize {
        self.ends.len()
    }

    /// Whether there are no paths.
    pub fn is_empty(&self) -> bool {
        self.ends.is_empty()
    }

    /// Frees the memory that no path uses.
    pub fn shrink(&mut self) {
        self.text.shrink_to_fit();
        self.ends.shrink_to_fit();
    }
}

/// Returns the folder that an index's paths lie under, ending in `/`, from the mount point `stated` in the index. The
/// leading `../../../`, the root every archive mounts at, is removed. Returns `None` if `stated` does not begin with
/// `../`, as when the index was decrypted with a wrong key.
pub fn mount_point(stated: &str) -> Option<String> {
    if !stated.starts_with("../") {
        return None;
    }
    let mut mount = stated.to_string();
    if !mount.ends_with('/') {
        mount.push('/');
    }
    if mount.starts_with(ROOT) {
        mount.drain(..ROOT.len());
    }
    Some(mount)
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
