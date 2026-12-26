// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::borrow::Cow;
use urtext_unreal_fixtures::LONGER_SECTIONS;

use super::*;

mod bundle;
mod five;
mod material;
mod mesh;
mod movement;
mod nameless;
mod package;
mod properties;
mod shader_maps;
mod static_mesh;
mod texture;

// The buffers of `lod`, of the files `payloads` holds.
fn held<'p>(lod: &Lod, payloads: &Payloads<'p>) -> Result<Option<Buffers<'p>>, Refused> {
    payloads.at(lod.place)?.map(|bytes| lod.buffers(bytes)).transpose()
}

static DEPARTING: Departures = Departures {
    unstated: Some(522),
    levels_flagged: true,
    offsets_from_here: true,
    longer_sections: Some(Cow::Borrowed(LONGER_SECTIONS)),
    longer_skeletons: true,
    bodies_apart: None,
    level_distances: None,
    listed_sections: true,
    sparse_distances: true,
    frozen: Some(Frozen { textures: 0xb0, entry: 32 }),
};
