// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::sync::OnceLock;

use urtext_names::one_name;
use urtext_packages::{Body, Object};

use crate::texture::{Texture, PROVIDER};

// What a reader has to look for in a whole package, kept with it. A file of many objects would otherwise be searched for each.
#[derive(Default)]
pub(crate) struct Searched {
    longer_sections: OnceLock<bool>,
    stray_provider: OnceLock<bool>,
}

// Whether the sections of the package's skeletal meshes are longer, which `Departures::longer_sections` tells.
pub(crate) fn longer_sections(body: &Body) -> bool {
    let longer = || body.departures().longer_sections.as_deref().is_some_and(|mark| body.object().header().name_texts().any(|name| one_name(name, mark)));
    *body.kept::<Searched>().longer_sections.get_or_init(longer)
}

// Whether an Oodle storage provider lies outside every texture. Nothing says which texture it is for.
pub(crate) fn stray_provider(body: &Body) -> bool {
    let stray = |object: Object| object.is_a(PROVIDER) && !object.outer().is_some_and(|outer| outer.is_a(Texture::CLASSES));
    *body.kept::<Searched>().stray_provider.get_or_init(|| body.object().package().objects().any(stray))
}
