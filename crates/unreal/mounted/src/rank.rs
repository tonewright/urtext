// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

// The order archives mount in, later over earlier: those that are no patch, then patches by number, then by name.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Rank(Option<u32>, String);

pub(crate) fn rank(name: &str) -> Rank {
    let name = name.to_ascii_lowercase();
    let stem = name.rsplit_once('.').map_or(&name[..], |(stem, _)| stem);
    let patch = stem.strip_suffix("_p").map(|rest| rest.rsplit_once('_').and_then(|(_, n)| n.parse().ok()).unwrap_or(0));
    Rank(patch, name)
}
