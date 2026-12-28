// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use urtext_unreal_fixtures::{bulk, container, data_table, five_mappings, five_texture, formatted, header_len, inline_maps, listing, montage, morph_target, nameless, object, package, pak, pak_as, pak_deleting, scripts, shader, skeletal_mesh_listing, skeleton_alone, still_chunks, texture, Bulk, Bundle, Cooked, Engine, Export, File, Filed, FiveBuffers, FiveMesh, FiveCooked, FiveMorph, FiveMoved, FiveSkin, FixtureLod, FixtureSection, FrozenMap, Held, KEY, Layout, Master, Material, Packing, Played, Shelved, Shelving, Shown, StillBuffers, StillMesh, Typed, Usmap, W};

use urtext_unity_fixtures::{scene, scrambled, skinned_renderer, Archive, MadeClip, MadeCurve, MadeMaterial, MadeMesh, MadeTexture, Serialized};

use crunch_fixtures::Packed;
use kraken_fixtures::{arrays, coded, huffman, quantum, stream, Back, Distances, Leviathan, Lz, Mermaid, Run, Step, Written, KRAKEN};

use urtext_unity::files::SerializedFile;
use urtext_unity::{Trees, Worker};

use crate::joined;
use crate::unity::indexer;

/// Returns valid inputs of the reader that [`crate::READERS`] names `reader`. Panics if there is no such reader.
pub fn seeds(reader: &str) -> Vec<Vec<u8>> {
    match reader {
        "kraken" => blocks(),
        "runs" => (0..32).chain((0x80..=0xff).step_by(7)).map(|flags| [&[flags, 11, 3, 2, 30, 9, 0, 0, 90, 220, 200, 3, 0, 203, 5, 1, 0, 0][..], b"the literals"].concat()).collect(),
        "blocks" => [Packing::Lz4, Packing::Zlib, Packing::Gzip, Packing::Zstd, Packing::Lzma].iter().zip(0..).flat_map(|(packing, codec)| {
            [(0..900u32).map(|n| (n * n / 7 % 40) as u8).collect(), vec![5; 3_000]].map(|data: Vec<u8>| [&[codec][..], &(data.len() as u32).to_le_bytes()[..3], &packing.pack(&data)].concat())
        }).collect(),
        "crunched" => [false, true].into_iter().flat_map(|alpha| [false, true].map(|skewed| Packed { skewed, ..Packed::patterned(20, 12, alpha, 3) }.bytes())).collect(),
        "bc7" => vec![[&[0, 0, 0, 1, 0, 0, 0, 0, 0, 1, 0, 0, 0, 1, 1][..], &[7; 16], &[9; 16], &[1; 4], &[0x84, 9]].concat()],
        "pak" => paks(),
        "container" => containers(),
        "package" => packages(),
        "bundle" => bundles(),
        "mappings" => [None, Some(Packing::Oodle), Some(Packing::Zstd)].map(|packing| Usmap { packing, ..usmap() }.bytes()).to_vec(),
        "library" => libraries(),
        "shader" => vec![shaders()],
        "archive" => [(7, None, false), (6, Some(Packing::Lz4), true), (8, Some(Packing::Lzma), false)].map(|(version, packing, list_last)| {
            Archive { version, list_last, raw: vec![2], ..Archive::hats(packing, &[5; 700]) }.bytes()
        }).to_vec(),
        "scrambled" => [Packing::Lz4, Packing::Oodle].map(|packing| [scrambled(&Archive::hats(Some(packing), &[5; 700])), vec![0; 9], scrambled(&Archive { block: 9, files: vec![("a.bin", vec![1; 30])], ..Archive::hats(Some(packing), &[]) })].concat()).to_vec(),
        "serialized" => [17, 21, 22].map(|format| Serialized::hats(format).bytes()).into_iter().chain([hats()]).collect(),
        "page" => [("a.bundle", Archive::of(vec![("CAB-1", hats()), ("CAB-2", Serialized::hats(22).bytes())]).bytes()), ("level0", Serialized { trees: false, ..Serialized::hats(21) }.bytes())].map(|(name, bytes)| {
            indexer().page(name, &bytes, &mut Worker::default()).expect("reads").bytes().to_vec()
        }).to_vec(),
        "trees" => {
            let trees = Trees::default();
            SerializedFile::read(&mut &hats()[..], &trees).expect("reads");
            vec![trees.bytes()]
        }
        "model" => {
            let channels = vec![[0, 0, 0, 3], [1, 0, 1, 52], [0; 4], [1, 8, 2, 4], [0; 4], [0; 4], [0; 4], [0; 4], [0; 4], [0; 4], [0; 4], [0; 4], [0, 12, 4, 2], [0, 16, 8, 2]];
            let mesh = MadeMesh {
                sections: vec![[0, 3, 0, 0, 0, 3], [6, 3, 0, 1, 0, 3]], indices: vec![0; 12], vertices: 3, channels, data: vec![1; 64 + 36],
                moved: vec![([1.0; 9], 0), ([2.0; 9], 2)], frames: vec![(0, 1, 100.0), (1, 1, 100.0)], shapes: vec![("a", 0, 1), ("b", 1, 1)],
                bind_poses: vec![[1.0; 16]], bones: vec![5], ..MadeMesh::default()
            };
            let texture = |format, levels, data| [vec![28], MadeTexture { size: (12, 8), format, levels, data, ..MadeTexture::default() }.bytes()].concat();
            let colours = vec![("_Color", [1.0; 4])];
            let wool = MadeMaterial { keywords: "_RIM _WOOL", queue: -1, textures: vec![("_MainTex", 28, [1.0; 4])], floats: vec![("_Cutoff", 0.5)], integers: vec![("_Layer", 3)], colours };
            let wool = [vec![21], wool.bytes()].concat();
            let apart = MadeTexture { size: (4, 4), format: 1, levels: 2, stream: (0, 20, "archive:/CAB-1/CAB-1.resS"), ..MadeTexture::default() };
            let textures = [[vec![28], apart.bytes()].concat(), texture(3, 2, vec![7; 360]), texture(12, 4, vec![7; 160]), texture(29, 2, Packed::patterned(12, 8, true, 2).bytes())];
            [[vec![43], mesh.bytes()].concat(), [vec![137], skinned_renderer(1, &[2, 3], 2)].concat()].into_iter().chain(textures).chain([wool, [vec![48], urtext_unity_fixtures::shader("Felt/Wool")].concat()]).chain(moves()).collect()
        }
        "skeleton" => {
            let mut scene = scene(&[(1, "a", 0), (2, "b", 1), (3, "c", 2), (4, "d", 2)]);
            scene.objects.push((9, 2, skinned_renderer(0, &[3, 4, 1, 0], 2)));
            vec![scene.bytes(), Archive { block: 300, ..Archive::of(vec![("CAB-1", scene.bytes())]) }.bytes()]
        }
        "layouts" => {
            let trees = Trees::default();
            let file = SerializedFile::read(&mut &hats()[..], &trees).expect("reads");
            vec![file.kinds().iter().filter_map(|kind| trees.layout(kind)).collect::<String>().into_bytes()]
        }
        other => panic!("no reader is named {other}"),
    }
}

fn hats() -> Vec<u8> {
    Serialized::bundled(&[("assets/fedora", 0, 9)]).bytes()
}

fn blocks() -> Vec<Vec<u8>> {
    let run = |literals, back, matched| Run { literals, back, matched };
    let runs = vec![run(1, Back::Recent(0), 16), run(9, Back::Stated(24), 300), run(2, Back::Recent(1), 40), run(30, Back::Stated(300), 5)];
    let lz = |delta, distances| Lz { before: vec![3; 8], literals: (0..90).map(|n| n % 5).collect(), runs: runs.clone(), delta, distances };
    let cases = [lz(false, Distances::Plain), lz(true, Distances::Plain), lz(false, Distances::Scaled(1)), lz(true, Distances::Scaled(12))];
    let packed = |halves| move |bytes: &[u8]| coded(bytes, halves);
    let steps = vec![Step::Short(3, Some(9), 15), Step::Short(0, None, 4), Step::Near(12, 95), Step::Far(0, 8), Step::Literals(64), Step::Far(0, 400)];
    let mermaid = |delta| Mermaid { before: vec![3; 8], literals: (0..90).map(|n| n % 5).collect(), halves: [steps.clone(), Vec::new()], size: 620, delta };
    let halved = Mermaid { literals: vec![1; 100], halves: [vec![Step::Near(8, (1 << 16) - 8)], vec![Step::Far(65_536, 65_436)]], size: 1 << 17, ..mermaid(false) };
    let leviathan = |written| Leviathan { before: vec![3; 8], literals: (0..90).map(|n| n % 5).collect(), runs: runs.clone(), written, apart: written == Written::Four, distances: Distances::Scaled(1) };
    let mixed: Vec<u8> = (0..900u32).map(|n| (n * n / 7 % 40) as u8).collect();
    let files = [huffman(&[1; 300], false), huffman(&[2; 40], false)].map(|file| file.expect("shorter"));
    let mut made: Vec<(Vec<u8>, usize)> = cases.iter().flat_map(|lz| {
        let size = lz.decoded().expect("matches inside the block").len();
        [lz.block(), lz.packed(&packed(false)), lz.packed(&packed(true))].map(|block| (block, size))
    }).collect();
    made.extend([mermaid(false).block(), mermaid(true).packed(&packed(false), true)].map(|block| (block, 620)));
    made.push((halved.packed(&packed(false), false), 1 << 17));
    made.extend(Written::ALL.map(|written| leviathan(written).made(&packed(written == Written::Whole)).expect("matches inside the block")).map(|(want, block)| (block, want.len())));
    made.extend([false, true].map(|halves| (quantum(&huffman(&mixed, halves).expect("shorter")), mixed.len())));
    made.extend([false, true].map(|narrow| (quantum(&arrays(&files, &[(0, 256), (1, 40), (0, 44)], narrow)), 340)));
    made.push((quantum(&stream(3, &[0, b'x', b'a', b'b', 0xfd, 1], 17)), 17));
    made.push((vec![0x8c, KRAKEN, 7, 0xff, 0xff, 0x5a], 300));
    made.push((vec![0xcc, KRAKEN, 1, 2, 3], 3));
    // `kraken` allows more than one chunk only if these high bits are set.
    let asked = |size: usize| size as u32 | if size > 4_096 { 0xf0_0000 } else { 0 };
    made.iter().map(|(block, size)| [&asked(*size).to_le_bytes()[..3], block].concat()).collect()
}

fn paks() -> Vec<Vec<u8>> {
    let held = |path: &'static str, compressed: bool, encrypted: Option<u8>| File { path, data: vec![1; 20], compressed, encrypted };
    let sealed = [held("Game/a.uexp", true, None), held("Game/b.uasset", true, Some(2)), held("Game/c.uasset", false, None), held("Game/d.uasset", false, Some(0))];
    let clear = [held("Game/a.uexp", true, None), held("Game/c.uasset", false, None)];
    let both = |reordered: bool| [pak(&sealed, reordered, Some(&KEY)).bytes, pak_deleting(&clear, &["Game/gone.uasset"], reordered, None).bytes];
    let older = [(6, 0, Packing::Zlib), (7, 0, Packing::Gzip), (8, 4, Packing::Lz4), (8, 5, Packing::Zstd), (9, 5, Packing::Zlib), (11, 5, Packing::Zstd)];
    let older = older.map(|(version, names, packing)| pak_as(&clear, &["Game/gone.uasset"], &Layout { version, names, packing, ..Layout::default() }).bytes);
    let made = [false, true].into_iter().flat_map(|reordered| both(reordered).map(|pak| (u8::from(reordered), pak)));
    // A texture with mips in the `.uexp`, the `.ubulk` and the `.uptnl`.
    let levels = [(64, Bulk::Ubulk { at: 0, len: 40, fixed: false }), (32, Bulk::Optional(8)), (16, Bulk::Inline(vec![9; 20])), (8, Bulk::Ubulk { at: 40, len: 9, fixed: false })];
    let (uasset, uexp) = package(&[Export { class: -1, outer: 0, name: "T_Skin", flags: 0, data: texture(false, None, &levels, false, header_len(1)) }], 1, 522, None);
    let skin = [("Game/T.uasset", uasset), ("Game/T.uexp", uexp), ("Game/T.ubulk", vec![7; 49]), ("Game/T.uptnl", vec![8; 8])];
    let skin = pak(&skin.map(|(path, data)| File { path, data, compressed: false, encrypted: None }), false, None).bytes;
    made.chain(older.map(|pak| (0, pak))).chain([(0, skin)]).map(|(flags, pak)| [&[flags][..], &pak].concat()).collect()
}

// Hashes take 20 bytes, and 8 from Unreal 5.8 on.
fn libraries() -> Vec<Vec<u8>> {
    [(20, Some(Packing::Lz4)), (20, Some(Packing::Oodle)), (8, Some(Packing::Zlib)), (8, Some(Packing::Zstd)), (20, None)].into_iter().flat_map(|(width, packing)| {
        let of = Shelved { maps: vec![(vec![1; width], vec![0, 1]), (vec![2; width], vec![1])], shaders: vec![(vec![3; 60], 5), (vec![4; 90], 0)], packing };
        let (list, groups) = of.grouped(&[vec![0, 1]]);
        [of.filed(), joined(6, &list, &groups[0].1)]
    }).collect()
}

fn containers() -> Vec<Vec<u8>> {
    let cooked = |number: u8, path, len: usize, compressed| Cooked { compressed, ..Cooked::of(number.into(), 1, path, vec![number; len]) };
    let chunks = [cooked(1, Some("Game/Hats/Top.uasset"), 90, true), cooked(2, Some("Game/Hats/Top.ubulk"), 40, false), cooked(3, None, 20, true), cooked(4, Some("Game/Hats/Tall/Silk.uasset"), 0, true), cooked(5, Some("loose.uasset"), 64, false)];
    let shelvings = [(2, Packing::Zlib, None, false, 0), (4, Packing::Oodle, None, false, 0), (5, Packing::Lz4, Some(&KEY), true, 2), (8, Packing::Zstd, None, true, 1)];
    let made = shelvings.map(|(version, packing, key, signed, apart)| container(&chunks, &Shelving { version, packing, key, signed, apart, block: 32, ..Shelving::default() }));
    made.into_iter().chain(shelves()).map(|(toc, parts)| joined(0, &toc, &parts[0])).collect()
}

fn packages() -> Vec<Vec<u8>> {
    let section = FixtureSection { slot: 0, first: 0, triangles: 2, base_vertex: 0, vertices: 3, bones: vec![0, 1] };
    let mesh = skeletal_mesh_listing(&[2], &[FixtureLod { sections: vec![section], inline: true }], true, 6, 3);
    let mesh = [Export { class: -3, outer: 0, name: "SkeletalMesh", flags: 0, data: mesh }, Export { class: -4, outer: 1, name: "MorphTarget", flags: 0, data: morph_target(&[0]) }];
    let levels = texture(true, Some(true), &[(64, Bulk::Inline(vec![9; 40])), (32, Bulk::AtEnd(8))], false, header_len(1));
    let header = header_len(2);
    let mut provider = W::default();
    object(&mut provider);
    formatted(&mut provider, true, header, |w| {
        w.i32(2).u32(64).u32(64).u32(1).i32(1).i32(1).u32(0);
        (0..10).for_each(|mode| _ = w.u32(u32::from(mode == 8)));
        bulk(w, &Bulk::Inline([&[9; 16][..], &[8]].concat()));
        w.u32(32).u32(32).u32(1).i32(0);
        bulk(w, &Bulk::Inline(vec![1, 2, 3]));
    });
    let empty = texture(true, Some(false), &[(64, Bulk::Unused), (32, Bulk::Unused)], false, header);
    let provided = [Export { class: -1, outer: 0, name: "T_Skin", flags: 0, data: empty }, Export { class: -2, outer: 1, name: "Provider", flags: 0, data: provider.0 }];
    let map: FrozenMap = ([1; 20], 0, vec![Some("MainTex"), None]);
    let instance = Material { class: "MaterialInstanceConstant", parent: -2, textures: vec![("BaseColor", -4)], switches: vec![("NormalMap", true, true)], maps: inline_maps(&[map]), ..Material::default() };
    let master = Material { class: "Material", cached: Some((vec!["Roughness"], vec![("BaseColor", -4)])), ..Material::default() };
    let made = [package(&mesh, 2, 0, None), package(&[Export { class: -1, outer: 0, name: "T_Skin", flags: 0, data: levels }], 1, 0, None), package(&provided, 2, 0, None), instance.package(), master.package(), data_table("Hat", &[("101", "/Game/A.A")])];
    let nod = |bones| Played { additive: Some("AAT_LocalSpaceBase"), ..Played::of(bones) }.package();
    let animated = [nod("one segment"), nod("wraps, samples left out"), montage(false, "EAnimLinkMethod::Proportional"), montage(true, "EAnimLinkMethod::Relative"), skeleton_alone()];
    let four = made.iter().chain(&animated).map(|(uasset, uexp)| joined(0, uasset, uexp));
    // Unreal 5: each release with a header of its own, read with mappings, and two packages that name their properties.
    let filed = |of: &Bundle, version| of.filed(&Filed { placed: version == 1018, celled: version == 1018, ..Filed::of(version) });
    let named = Bundle { exports: vec![Shown { name: "Root", outer: Held::Nothing, class: Held::Script("/Script/Engine/Texture2D"), public: None, flags: 0, data: vec![0; 40] }], stated: Some(1012), ..Bundle::default() };
    let five: Vec<_> = fives().iter().zip([1004, 1009, 1013, 1018]).map(|(of, version)| filed(of, version)).chain([filed(&named, 1012), filed(&five_master(Engine::Five0, true), 1004)]).collect();
    four.chain(five.iter().map(|(uasset, uexp)| joined(1, uasset, uexp))).collect()
}

fn bundles() -> Vec<Vec<u8>> {
    let (five, names, load) = scripts(&["/Script/Engine", "/Script/Engine/Texture2D", "/Script/Engine/Default__Texture2D=/Script/Engine/Texture2D"]);
    let apart = |engine: Engine| match engine {
        Engine::Four => joined(4, &names, &load),
        Engine::Five0 => listing(1, &[(4, &[5, 6])]),
        _ => five.clone(),
    };
    let mut made: Vec<Vec<u8>> = Engine::ALL.iter().map(|&engine| {
        let class = Held::Script("/Script/Engine/Texture2D");
        let shown = |name, outer, data| Shown { name, outer, class, public: Some(name), flags: 0, data };
        let of = Bundle {
            engine,
            packages: vec!["/Game/Hats/T_Felt"],
            imports: vec![Held::Nothing, class, Held::Package(0, "T_Felt"), Held::Package(0, "Lace")],
            exports: vec![shown("Top", Held::Nothing, vec![1; 40]), shown("Ruban", Held::Export(0), vec![0; 20])],
            payloads: vec![(64, 4, 0x1_0100, 0)],
            stated: (engine == Engine::Five3).then_some(1009),
            ..Bundle::default()
        };
        joined(2 * u8::from(engine == Engine::Five0), &of.bytes(), &apart(engine))
    }).collect();
    made.extend([Engine::Four, Engine::Five4].map(|engine| {
        let shown = Shown { name: "Lit", outer: Held::Nothing, class: Held::Script("/Script/Engine/Lamp"), public: None, flags: 0, data: lamp() };
        let of = Bundle { engine, flags: 0x2000, exports: vec![shown], ..Bundle::default() };
        let (five, names, load) = scripts(&["/Script/Engine", "/Script/Engine/Lamp"]);
        joined(0, &of.bytes(), &joined(5, &usmap().bytes(), &if engine == Engine::Four { joined(4, &names, &load) } else { five }))
    }));
    let (five, ..) = scripts(&["/Script/Engine", FIVES[0], FIVES[1], FIVES[2]]);
    let apart = joined(5, &five_mappings().bytes(), &five);
    made.extend(fives().iter().map(|of| joined(1, &of.bytes(), &apart)));
    made.extend(stills());
    let (five, ..) = scripts(&["/Script/Engine", "/Script/Engine/Material"]);
    let apart = joined(5, &Master::mappings().bytes(), &five);
    made.extend([(Engine::Five0, true), (Engine::Five4, false)].map(|(engine, named)| joined(1, &five_master(engine, named).bytes(), &apart)));
    made
}

fn five_master(engine: Engine, named: bool) -> Bundle {
    Master { engine, named, scalars: vec!["Roughness"], textures: vec![("BaseColor", true), ("NormalMap", false)], unnamed: 0 }.bundle()
}

fn shelves() -> impl Iterator<Item = (Vec<u8>, Vec<Vec<u8>>)> {
    [(Engine::Four, None, 3), (Engine::Five0, Some(0), 5), (Engine::Five6, Some(6), 5)].into_iter().map(|(engine, release, version)| {
        container(&still_chunks(engine, release, 0), &Shelving { version, packing: Packing::Lz4, block: 256, ..Shelving::default() })
    })
}

fn stills() -> Vec<Vec<u8>> {
    const CLASS: &str = "/Script/Engine/StaticMesh";
    let (five, names, load) = scripts(&["/Script/Engine", CLASS]);
    let kinds = [(Engine::Four, None, true), (Engine::Four, None, false), (Engine::Five0, Some(1), false), (Engine::Five3, Some(3), false), (Engine::Five4, Some(5), false), (Engine::Five6, Some(6), true), (Engine::Five6, Some(8), false)];
    kinds.into_iter().map(|(engine, release, departing)| {
        let mesh = StillMesh { whole: true, departing, ..StillMesh::plain(release, &[StillBuffers::Inline, StillBuffers::Apart(0)]) };
        let level = mesh.level_buffers();
        // The reader is given the package as its own `.ubulk`, so the bulk data's offset points at the inline level's
        // buffers.
        let at = |place: u64| Bundle::nameless(engine, vec![(CLASS, mesh.bytes())], vec![(place, level.len() as u64, 0x1_0100, 0)]).bytes();
        let place = at(0).windows(level.len()).position(|held| held == level).expect("the first level's");
        let apart = if engine == Engine::Four { joined(4, &names, &load) } else { five.clone() };
        joined(u8::from(!departing), &at(place as u64), &joined(5, &five_mappings().bytes(), &apart))
    }).collect()
}

const FIVES: [&str; 3] = ["/Script/Engine/SkeletalMesh", "/Script/Engine/MorphTarget", "/Script/Engine/Texture2D"];

const MOVED: &[FiveMoved] = &[(0, [0.5; 3], [0.25; 3]), (1, [1.0; 3], [0.0; 3])];

fn fives() -> Vec<Bundle> {
    let morph = |sourced, cooked, moved| FiveMorph { levels: 2, sourced, cooked, moved };
    let kinds = [
        (Engine::Five0, FiveSkin::Varying, FiveBuffers::Apart(0), morph(false, None, Some([MOVED, &[]]))),
        (Engine::Five2, FiveSkin::Finer, FiveBuffers::Apart(0), morph(false, None, None)),
        (Engine::Five4, FiveSkin::Finer, FiveBuffers::Inline, morph(true, None, None)),
        (Engine::Five6, FiveSkin::Varying, FiveBuffers::Paid(2), morph(true, Some(FiveCooked::Packed { moved: MOVED, close: true, unit: 1 }), None)),
    ];
    kinds.into_iter().map(|(engine, skin, place, morph)| {
        let mesh = FiveMesh { engine, skin, buffers: [FiveBuffers::Inline, place], cloth: 1, coloured: true, moved: Some(&[MOVED]) };
        let len = mesh.level_buffers(true).len() as u64;
        let mut stated = W::default();
        stated.u32(0x40).u32(2).u32(2).u64(0).u8(8).u8(9);
        let level = if engine == Engine::Five0 { stated.0 } else { vec![1, 0, 0, 0, 8, 9] };
        let texture = five_texture((engine >= Engine::Five4).then_some(true), engine >= Engine::Five4, &[(64, level)]);
        Bundle::nameless(engine, FIVES.into_iter().zip([mesh.bytes(&[2]), morph.bytes(0), texture]).collect(), vec![(0, len, 0x1_0100, 0), (0, 2, 0x40, 0), (0, len, 0x40, 0)])
    }).collect()
}

fn usmap() -> Usmap {
    const INT: Typed = Typed::Plain(2);
    const HAT: Typed = Typed::Struct("Hat");
    let lamp = vec![
        (0, 2, "Watts", INT),
        (2, 1, "Hats", Typed::Array(&HAT)),
        (3, 1, "Blend", Typed::Enum(&Typed::Plain(0), "EBlend")),
        (4, 1, "Named", Typed::Map(&Typed::Plain(5), &HAT)),
        (5, 1, "Label", Typed::Plain(11)),
        (6, 1, "Bent", Typed::Optional(&Typed::Set(&Typed::Struct("Vector")))),
        (7, 1, "Lit", Typed::Plain(1)),
    ];
    Usmap {
        stated: Some((522, 1012)),
        enums: vec![("EBlend", vec![(0, "Opaque"), (1, "Masked")])],
        structs: vec![("Lamp", Some("Clothing"), 8, lamp), ("Hat", None, 1, vec![(0, 1, "Brim", INT)]), ("Clothing", None, 1, vec![(0, 1, "Price", INT)])],
        ..Usmap::default()
    }
}

fn lamp() -> Vec<u8> {
    let hat = [nameless(&[(0, false)]), vec![4, 0, 0, 0]].concat();
    let word = |n: u32| n.to_le_bytes().to_vec();
    let stated = nameless(&[(0, true), (1, false), (2, false), (3, false), (4, false), (5, false), (6, false), (7, true), (8, false)]);
    [stated, word(60), word(2), hat.clone(), hat.clone(), vec![1], word(0), word(1), word(1), word(0), hat, word(0), vec![0xff], word(0), word(1), word(0), word(0), word(9), word(0)].concat()
}

fn shaders() -> Vec<u8> {
    let (head, tail) = shader(&[0, 2, 0x0100_0000, u32::MAX, 0x0100_0e07, 0x0100_1008, u32::MAX], &["View", "Material"]);
    joined(0, &head, &tail)
}

// Animation clips with every form of a curve.
fn moves() -> impl Iterator<Item = Vec<u8>> {
    let clip = |name| clips::clips(clips::MADE).into_iter().find(|clip| clip.name == name).expect("made");
    let count = |bytes: &[u8]| u32::from_le_bytes(bytes[16..20].try_into().expect("four bytes"));
    let (bones, curves) = (clip("one segment").transforms, clip("one float").floats);
    let (tracks, floats) = (count(bones), count(curves));
    let mut packed = bones.to_vec();
    packed.resize(packed.len().next_multiple_of(16), 0);
    packed.extend(curves);
    let transforms = (0..tracks).flat_map(|bone| [2, 1, 3].map(|property| [bone, property, 4, 0, 0]));
    let others = (0..floats + 3).map(|n| [0, n, 23, 22, 0]);
    let streamed = (vec![(f32::MIN, vec![(0, [0.0, 0.0, 0.0, 1.0])]), (0.5, vec![(0, [1.0, 1.0, 2.0, 1.0])]), (f32::INFINITY, vec![])], 1);
    let built = MadeClip { bindings: transforms.chain(others).collect(), acl: (packed, vec![], tracks * 10 + floats), streamed: streamed.clone(), dense: (vec![0.0, 1.0, 2.0], 1), constant: vec![4.0], ..MadeClip::default() };
    let apart = clip("split, samples apart");
    let tracks = count(apart.transforms);
    let split = MadeClip { bindings: (0..tracks).flat_map(|bone| [2, 1, 3].map(|property| [bone, property, 4, 0, 0])).collect(), acl: (apart.transforms.to_vec(), apart.database.to_vec(), tracks * 10), ..MadeClip::default() };
    // The samples lie among dense numbers that no curve has.
    let mut held = apart.bulk.to_vec();
    held.resize(held.len().next_multiple_of(4), 0);
    let split = MadeClip { dense: (held.as_chunks().0.iter().map(|&number| f32::from_le_bytes(number)).collect(), 0), ..split };
    let at = split.bytes().windows(held.len()).position(|bytes| bytes == held).expect("holds them");
    let split = MadeClip { stream: (at as u32, apart.bulk.len() as u32, "CAB-1.resS"), ..split };
    let small = MadeClip { bindings: vec![[7, 4, 4, 4, 0], [8, 2, 4, 0, 0]], constant: vec![1.0; 7], reference: vec![1.0; 8], streamed: (streamed.0, 1), ..MadeClip::default() };
    let small = MadeClip { bindings: [small.bindings.clone(), vec![[9, 3, 212, 0, 1]]].concat(), objects: vec![5], ..small };
    let keys = |numbers: usize| [0.0, 0.5, 1.0].map(|time| (time, vec![time; 3 * numbers], 3, vec![0.5; 2 * numbers])).to_vec();
    let curve = |numbers, modes| MadeCurve { path: "Hat/Pin", property: ("blendShape.Smile", 137), keys: keys(numbers), modes };
    let legacy = MadeClip { legacy: true, curves: vec![(0, curve(4, [2, 2, 4])), (2, curve(3, [2, 2, 1])), (5, curve(1, [1, 1, 4]))], pictures: vec![(0.0, 7), (0.5, 0)], events: vec![(0.5, "Chime")], ..MadeClip::default() };
    [built, split, small, legacy].into_iter().map(|clip| [vec![74], clip.bytes()].concat())
}
