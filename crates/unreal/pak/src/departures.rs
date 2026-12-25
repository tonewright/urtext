// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

/// How a game's paks depart from what the engine writes, one field a difference. A studio
/// that changes its engine changes these, and nothing in a pak says so but its version.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PakDepartures {
    /// The one version its paks state, any other refused; every version this reader knows where none.
    pub version: Option<u32>,
    /// Whether the bits of an encoded entry's first word lie in another order.
    pub bits_reordered: bool,
    /// Whether a byte after that word says how much of the file is encrypted: 0 all of it, 1 its first 2 MB, 2 its
    /// first 2 KB, 4 none.
    pub partly_encrypted: bool,
    /// Whether an encoded entry states its size before its offset.
    pub size_first: bool,
}

impl PakDepartures {
    /// None: the paks of the engine as Epic ships it.
    pub const STOCK: PakDepartures = PakDepartures { version: None, bits_reordered: false, partly_encrypted: false, size_first: false };
}
