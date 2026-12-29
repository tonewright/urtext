// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use urtext_unreal::files::{Ranges, Reader};
use urtext_unreal::names::game_path;
use urtext_unreal::{Game, Mounted, SkeletalMesh, StaticMesh, Texture, Worker};

use crate::packages::{objects, mapped, DEPARTING};

// Larger files are not read whole, to keep each run fast.
pub(crate) const MOST_READ: u64 = 1 << 20;

// Reads the first files and packages of `mounted` as a host does, with the levels of its textures and meshes.
pub(crate) fn packages(mounted: Mounted<Vec<u8>>, departs: bool) {
    let (mut reader, mut whole) = (Reader::default(), Vec::new());
    for path in mounted.paths().take(8) {
        assert!(mounted.holds(path));
        if mounted.member(path, &mut reader).is_ok_and(|member| member.is_some_and(|member| member.len() <= MOST_READ)) {
            _ = mounted.read(path, &mut reader, &mut whole);
        }
    }
    let departures = if departs { DEPARTING.clone() } else { Default::default() };
    let game = Game::new(mounted, departures).with_mappings(mapped());
    let mut worker = Worker::default();
    for path in game.files().packages().into_iter().take(4) {
        assert!(game.files().holds(path));
        if let Some(named) = path.rsplit_once('.').and_then(|(stem, _)| game_path(stem)) {
            assert!(named.contains('.') || game.files().package_named(&named).is_some(), "each is found by its name");
        }
        let Ok(opened) = game.package(path, &mut worker) else { continue };
        let Ok(mut loaded) = opened.expect("it is held").load() else { continue };
        objects(&loaded.package);
        for named in loaded.package.header().packages().take(4) {
            assert!(game.files().package_named(&named).is_none_or(|path| game.files().holds(path)));
        }
        if let Ok(Some(texture)) = loaded.package.find(Texture::read) {
            texture.levels.iter().for_each(|level| _ = loaded.streams.pixels(level).map(|level| level.map(<[u8]>::len)));
        }
        let lods = [loaded.package.find(SkeletalMesh::read).ok().flatten().map(|mesh| mesh.lods), loaded.package.find(StaticMesh::read).ok().flatten().map(|mesh| mesh.lods)];
        lods.iter().flatten().flatten().for_each(|lod| _ = loaded.streams.buffers(lod).map(|buffers| buffers.map(|buffers| buffers.vertex_count())));
    }
}
