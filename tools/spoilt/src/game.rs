// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use urtext_unreal::{Game, Mappings, Mounted, SkeletalMesh, StaticMesh, Texture, Worker};
use urtext_unreal_fixtures::five_mappings;

use crate::packages::{objects, DEPARTING};

/// The first packages of what is mounted, read as a host reads them: each header, its objects, and what of them lies in
/// another file.
pub(crate) fn packages(mounted: Mounted<Vec<u8>>, departs: bool) {
    let departures = if departs { DEPARTING.clone() } else { Default::default() };
    let game = Game::new(mounted, departures).mapped(Mappings::read(&five_mappings().bytes()).expect("the fixtures' own"));
    let mut worker = Worker::default();
    for path in game.files().packages().into_iter().take(4) {
        assert!(game.files().holds(path));
        let Ok(opened) = game.package(path, &mut worker) else { continue };
        let Ok(mut loaded) = opened.expect("it is held").objects() else { continue };
        objects(&loaded.package, loaded.objects);
        if let Ok(Some(texture)) = Texture::read(&loaded.package, loaded.objects) {
            (0..texture.levels.len()).for_each(|n| _ = loaded.streams.level(&texture, n).map(|level| level.map(<[u8]>::len)));
        }
        let lods = [SkeletalMesh::read(&loaded.package, loaded.objects).ok().flatten().map(|mesh| mesh.lods), StaticMesh::read(&loaded.package, loaded.objects).ok().flatten().map(|mesh| mesh.lods)];
        lods.iter().flatten().flatten().for_each(|lod| _ = loaded.streams.buffers(lod).map(|buffers| buffers.map(|buffers| buffers.vertices())));
    }
}
