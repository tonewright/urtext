// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Lists the skinned meshes in some files of a game, with what draws each and how many of its bones are found:
//!
//! ```text
//! cargo run --release -p urtext-unity --example models -- <file>...
//! ```
//!
//! A mesh is only found if its file is among them. For `URTEXT_TABLES` and `URTEXT_LAYOUTS`, see `objects`.

mod supplied;

use std::error::Error;
use std::path::Path;

use urtext_unity::{Asset, Game, GameObject, Indexer, Mesh, OnDisk, SkinnedRenderer, Trees, Wanted, Worker};

fn main() -> Result<(), Box<dyn Error>> {
    let trees = Trees::default();
    supplied::layouts(&trees)?;
    let mut indexer = Indexer::new(Wanted::new(SkinnedRenderer::CLASSES.iter().copied())).with_trees(trees);
    if let Some(tables) = supplied::tables()? {
        indexer = indexer.with_tables(tables);
    }
    let (mut files, mut worker) = (Vec::new(), Worker::default());
    for path in std::env::args().skip(1) {
        let path = Path::new(&path);
        let (disk, name) = (OnDisk::open(path)?, path.file_name().ok_or("name files")?);
        let page = indexer.page(&name.to_string_lossy(), &disk, &mut worker)?;
        files.push((disk, page));
    }
    let game = indexer.game(files)?;
    for asset in game.catalogue().assets() {
        match model(&game, &asset, &mut worker) {
            Ok(shown) => println!("{shown}"),
            Err(why) => println!("object {}: {why}", asset.id),
        }
    }
    Ok(())
}

fn model(game: &Game<OnDisk>, asset: &Asset, worker: &mut Worker) -> Result<String, Box<dyn Error>> {
    let file = game.open(asset.file, worker)?;
    let loaded = game.load(&file, asset.id, worker)?;
    let renderer = SkinnedRenderer::read(&loaded.fields()?)?.ok_or("it is no renderer")?;

    let object = game.follow(&file, renderer.object.ok_or("it draws no object")?, worker)?;
    let object = game.load(&object.file, object.id, worker)?;
    let name = GameObject::read(&object.fields()?)?.map_or_else(String::new, |object| object.name.to_string());
    let Some(mesh) = renderer.mesh else { return Ok(format!("{name}: its mesh is set while the game runs")) };

    // The vertices lie beside the mesh, which can be in another file than the renderer.
    let target = game.follow(&file, mesh, worker)?;
    let (loaded, mut bytes) = (game.load(&target.file, target.id, worker)?, Vec::new());
    let mesh = Mesh::read(&loaded.fields()?)?.ok_or("it draws no mesh")?;
    let vertices = mesh.vertices(game.fetch(&target.file, &mesh.data, worker, &mut bytes)?)?;
    let indices: usize = mesh.sections.iter().map(|section| section.count as usize).sum();

    let skeleton = game.skeleton(&file, &renderer.bones, worker)?.skeleton;
    let found = skeleton.joints_of(&mesh.bone_hashes).iter().flatten().count();
    Ok(format!("{name}: {}, {} vertices, {indices} indices in {} sections, {found} of {} bones in {} joints", mesh.name, vertices.count(), mesh.sections.len(), mesh.bone_hashes.len(), skeleton.joints().len()))
}
