// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

// A file refers to another by a path (`archive:/CAB-1/CAB-1`, `Library/unity default resources`), of which only the last part
// is a name that the other file has. The engine ignores the case of its letters.
fn last(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

// Whether two paths name the same file, as the engine compares them.
pub(crate) fn same_file(one: &str, other: &str) -> bool {
    last(one).eq_ignore_ascii_case(last(other))
}

// Equal for paths that `same_file` finds equal. It is saved, so it never changes without a new form of page.
pub(crate) fn hash(path: &str) -> u64 {
    cityhasher::hash(last(path).to_ascii_lowercase())
}
