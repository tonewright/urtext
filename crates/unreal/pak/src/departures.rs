// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

/// How a game's paks differ from the stock engine's, for a studio that changed its engine. Nothing in such a pak says
/// so, except perhaps its version.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PakDepartures {
    /// The only version to accept, or `None` for all known. Others fail with
    /// [`Refused::Version`](crate::Refused::Version).
    pub version: Option<u32>,
    /// Whether the bits of an encoded entry's first word are in another order.
    pub bits_reordered: bool,
    /// Whether a byte after that word says how much of the file is encrypted: 0 for all of it, 1 for the first 2 MB, 2
    /// for the first 2 KB, 4 for none.
    pub partly_encrypted: bool,
    /// Whether an encoded entry states its size before its offset.
    pub size_first: bool,
}

impl PakDepartures {
    /// The stock engine's paks, with no difference.
    pub const STOCK: PakDepartures = PakDepartures { version: None, bits_reordered: false, partly_encrypted: false, size_first: false };
}
