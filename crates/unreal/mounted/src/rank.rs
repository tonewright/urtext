// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

/// Where a container of a folder mounts, by its name: later over earlier.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Rank(Option<u32>, String);

/// The rank of the `.pak` or `.utoc` file named `name`: a patch (`…_P.pak`) over every other, a higher patch
/// (`…_2_P.pak`) over a lower, and the rest by name, whatever its case, a pak under the container of its name. A folder's
/// containers are sorted by it before they are mounted.
pub fn rank(name: &str) -> Rank {
    let name = name.to_ascii_lowercase();
    let stem = name.rsplit_once('.').map_or(&name[..], |(stem, _)| stem);
    let patch = stem.strip_suffix("_p").map(|rest| rest.rsplit_once('_').and_then(|(_, n)| n.parse().ok()).unwrap_or(0));
    Rank(patch, name)
}
