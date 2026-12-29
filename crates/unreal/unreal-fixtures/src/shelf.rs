// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use urtext_ids::PackageId;

use crate::five::FIVE_NAMES;
use crate::{listing, scripts, Bundle, Cooked, Engine, Held, Shown, StillBuffers, StillMesh};

/// The path of the static mesh's class.
pub const STILL_CLASS: &str = "/Script/Engine/StaticMesh";
const TOP: &str = "/Game/Body/Top";
/// The package of the mesh's material.
pub const STILL_MATERIAL: &str = "/Game/Body/MI_Hair";

/// Returns an export that other packages can import by `name`, of the engine's class `class`.
pub fn shown(name: &'static str, class: &'static str, data: Vec<u8>) -> Shown {
    Shown { name, outer: Held::Nothing, class: Held::Script(class), public: Some(name), flags: 0, data }
}

/// Returns the package `/Game/Body/Top` of a static mesh, and its `.ubulk`, which holds the second level. The material
/// lies in `/Game/Body/MI_Hair`. `release` is that of [`StillMesh`], and a second export holds `filler` zero bytes.
pub fn still_package(engine: Engine, release: Option<u8>, filler: usize) -> (Bundle, Vec<u8>) {
    let mesh = StillMesh::plain(release, &[StillBuffers::Inline, StillBuffers::Apart(0)]);
    let level = mesh.level_buffers();
    let top = Bundle {
        engine,
        path: TOP,
        names: FIVE_NAMES.to_vec(),
        flags: 0x2000,
        packages: vec![STILL_MATERIAL],
        imports: vec![Held::Package(0, "Lace")],
        exports: vec![shown("Top", STILL_CLASS, mesh.bytes()), shown("Rest", "/Script/Engine", vec![0; filler])],
        payloads: if engine < Engine::Five2 { vec![] } else { vec![(0, level.len() as u64, 0x1_0100, 0)] },
        ..Bundle::default()
    };
    (top, level)
}

/// Returns the chunks of a container with [`still_package`], its material's package and the engine's own objects. The
/// chunk types are those of table version 3 for Unreal 4 and of version 5 for Unreal 5.
pub fn still_chunks(engine: Engine, release: Option<u8>, filler: usize) -> Vec<Cooked> {
    let (top, level) = still_package(engine, release, filler);
    let hair = Bundle { engine, path: STILL_MATERIAL, exports: vec![shown("Lace", STILL_CLASS, vec![])], ..Bundle::default() };
    let (five, names, load) = scripts(&["/Script/Engine", STILL_CLASS]);
    let [package, bulk, header] = if engine == Engine::Four { [2, 3, 10] } else { [1, 2, 6] };
    let [top_id, hair_id] = [TOP, STILL_MATERIAL].map(|path| PackageId::of(path).0);
    let mut chunks = vec![
        Cooked::of(top_id, package, Some("Client/Content/Body/Top.uasset"), top.bytes()),
        Cooked::of(top_id, bulk, Some("Client/Content/Body/Top.ubulk"), level),
        Cooked::of(hair_id, package, Some("Client/Content/Body/MI_Hair.uasset"), hair.bytes()),
        Cooked::of(77, header, None, listing(2, &[(top_id, &[hair_id])])),
    ];
    match engine {
        Engine::Four => chunks.extend([Cooked::of(0, 7, None, load), Cooked::of(0, 8, None, names)]),
        _ => chunks.push(Cooked::of(0, 5, None, five)),
    }
    chunks
}
