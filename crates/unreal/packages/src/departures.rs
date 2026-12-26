// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::borrow::Cow;

/// How a game's cooked packages differ from what the stock engine writes, one field for each difference. The default is
/// the stock engine. No package says that its engine was changed, so the caller has to.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Departures {
    /// The engine's file version for packages that state none (522 for Unreal 4.26 and 4.27). A version of Unreal 4 is
    /// ignored for a package of Unreal 5, and the reverse. If no version applies, a package of Unreal 5 or of a
    /// container is read by what its header shows. An Unreal 4 package of a pak is then refused.
    pub unstated: Option<i32>,
    /// Whether a texture may have a flag before its pixel formats that says whether its own data holds its levels. The
    /// stock engine writes the flag from Unreal 5.3 on.
    pub levels_flagged: bool,
    /// Whether the offset past a pixel format's data counts from the offset itself rather than from the start of the
    /// package. The stock engine counts so from Unreal 5 on.
    pub offsets_from_here: bool,
    /// A name that, if a package's name map holds it, adds four bytes to each section of its skeletal meshes.
    pub longer_sections: Option<Cow<'static, str>>,
    /// Whether a reference skeleton is followed by a second map of bones by name and four more bytes.
    pub longer_skeletons: bool,
    /// The boolean property that says a static mesh leaves out the reference to its collision body (`BodySetup`).
    pub bodies_apart: Option<Cow<'static, str>>,
    /// The boolean property that says a draw distance for each level may follow a static mesh's render data.
    pub level_distances: Option<Cow<'static, str>>,
    /// Whether each section of a static mesh has an extra list of four-byte numbers.
    pub listed_sections: bool,
    /// Whether an Unreal 4 engine writes a static mesh's distance fields in the form of Unreal 5.
    pub sparse_distances: bool,
    /// Where a frozen shader map holds the textures a material binds. If `None`, inline shader maps are refused.
    pub frozen: Option<Frozen>,
}

impl Departures {
    /// The stock engine, which is also the default.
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

/// Where the 2D texture parameters lie in a frozen shader map's uniform buffer. The layout belongs to one engine build,
/// and no file states it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Frozen {
    /// The byte offset, in the frozen content, of the array of texture parameters.
    pub textures: usize,
    /// The size of one texture parameter in bytes.
    pub entry: usize,
}
