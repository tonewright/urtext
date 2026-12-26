// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::borrow::Cow;

/// How a game's cooked packages depart from what the engine writes, one field a difference; the default departs
/// nowhere. A studio that changes its engine changes these, and nothing in a package says so.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Departures {
    /// The engine's file version a package stating none was cooked at (522 is 4.26's and 4.27's). Unreal 4's says nothing of
    /// a package of Unreal 5, nor the other way. Where it says none, one of Unreal 5 or of a container is read by what its
    /// header shows, and a pak's of Unreal 4 is refused.
    pub unstated: Option<i32>,
    /// Whether a texture may state, before its formats, whether its levels hold their bytes.
    pub levels_flagged: bool,
    /// Whether the offset past a pixel format's data counts from itself rather than from the package's start.
    pub offsets_from_here: bool,
    /// The name whose presence in a package's name map means four more bytes in each section of its meshes.
    pub longer_sections: Option<Cow<'static, str>>,
    /// Whether a second map of bones by name, and four bytes, follow a reference skeleton's own.
    pub longer_skeletons: bool,
    /// The boolean property by which a static mesh says that the number of its collision body is left out.
    pub bodies_apart: Option<Cow<'static, str>>,
    /// The boolean property by which a static mesh says that how far each level is drawn may follow what it is rendered with.
    pub level_distances: Option<Cow<'static, str>>,
    /// Whether each section of a static mesh holds a list of numbers more.
    pub listed_sections: bool,
    /// Whether an Unreal 4 writes a static mesh's distance fields as Unreal 5 does.
    pub sparse_distances: bool,
    /// Where a frozen shader map holds what a material binds; inline shader maps are refused where none.
    pub frozen: Option<Frozen>,
}

impl Departures {
    /// Departing nowhere, as the default does.
    pub const STOCK: Departures = Departures {
        unstated: None,
        levels_flagged: false,
        offsets_from_here: false,
        longer_sections: None,
        longer_skeletons: false,
        bodies_apart: None,
        level_distances: None,
        listed_sections: false,
        sparse_distances: false,
        frozen: None,
    };
}

/// Where a frozen shader map's uniform buffer holds its 2D texture parameters: a layout of one engine build's, which
/// no file states.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Frozen {
    /// Where the array of them lies in the frozen content.
    pub textures: usize,
    /// The bytes one of them takes.
    pub entry: usize,
}
