// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::path::PathBuf;

/// Returns the path of a file in an archive as one below the folder it is written to. An archive states its paths itself,
/// so one may try to leave the folder: the result is `None` unless the path stays inside on every system.
pub fn safe_path(path: &str) -> Option<PathBuf> {
    // Windows drops a dot or a space at the end of a name, and opens a device for these names, whatever extension
    // follows.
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
        assert_eq!(super::safe_path("Game/Content/a.uasset"), Some(["Game", "Content", "a.uasset"].iter().collect()));
        assert!(["Game/.a", "com/console", "a/null.b", "a/com10"].iter().all(|path| super::safe_path(path).is_some()));
        for path in ["../a", "Game/../../a", "/etc/a", "C:/a", "Game/a:b", "Game\\..\\a", "Game//a", "./a", "", "a/NUL", "aux/a", "a/Com1.uasset", "a/con .txt", "a/b.", "a/b ", "a/b\n", "a/b?"] {
            assert_eq!(super::safe_path(path), None, "{path}");
        }
    }
}
