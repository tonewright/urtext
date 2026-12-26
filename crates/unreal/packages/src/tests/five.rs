// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::{Departures, Mappings, MorphTarget, Package, Payloads, Place, Refused, Scripts, Shared, SkeletalMesh, Slot, Texture, Unprep};
use urtext_unreal_fixtures::{five_mappings, five_texture, scripts, Bundle, Engine, Filed, FiveBuffers, FiveMesh, FiveMorph, FiveSkin, Held, Payload, Shown, W, FIVE_NAMES};

// The engine that cooked a package, the version its departures say it is of, and the version of the files a pak keeps it in,
// or none where a container does.
type Of = (Engine, Option<i32>, Option<i32>);

// Every header's shape, stating nothing and stating the last version it is of.
const FIVES: [Of; 16] = [
    (Engine::Five0, None, None),
    (Engine::Five0, Some(1008), None),
    (Engine::Five2, None, None),
    (Engine::Five3, None, None),
    (Engine::Five3, Some(1009), None),
    (Engine::Five4, None, None),
    (Engine::Five4, Some(1013), None),
    (Engine::Five6, None, None),
    (Engine::Five6, Some(1018), None),
    (Engine::Five0, None, Some(1004)),
    (Engine::Five0, None, Some(1008)),
    (Engine::Five2, None, Some(1009)),
    (Engine::Five4, None, Some(1012)),
    (Engine::Five4, Some(1013), Some(1013)),
    (Engine::Five6, None, Some(1017)),
    (Engine::Five6, None, Some(1018)),
];
const PLAIN: FiveMorph = FiveMorph { levels: 2, sourced: false, cooked: None, moved: None };

// What `seen` makes of a nameless package holding `exports`, of a class and their bytes each, that states nothing.
fn holding<T>((engine, stated, filed): Of, payloads: Vec<Payload>, exports: Vec<(&'static str, Vec<u8>)>, seen: impl FnOnce(&Package, &[u8]) -> T) -> T {
    let (five, ..) = scripts(&["/Script/Engine", "/Script/Engine/SkeletalMesh", "/Script/Engine/MorphTarget", "/Script/Engine/Texture2D"]);
    let scripts = Scripts::read(&five).expect("reads");
    let shown = |(class, data)| Shown { name: "Root", outer: Held::Nothing, class: Held::Script(class), public: None, flags: 0, data };
    let bundle = Bundle {
        engine,
        names: FIVE_NAMES.to_vec(),
        flags: 0x2000,
        packages: vec!["/Game/Body/MI_Hair"],
        imports: vec![Held::Package(0, "MI_Hair")],
        exports: exports.into_iter().map(shown).collect(),
        payloads,
        ..Bundle::default()
    };
    let departures = Departures { unstated: stated, ..Departures::STOCK };
    let mappings = Mappings::read(&five_mappings().bytes()).expect("reads");
    if let Some(version) = filed {
        let (uasset, uexp) = bundle.filed(&Filed::of(version));
        return seen(&Package::read(&uasset, &departures).expect("reads").mapped(&mappings), &uexp);
    }
    let bytes = bundle.bytes();
    let package = Package::in_container(&bytes, Shared { scripts: Some(&scripts), imported: None }, &departures).expect("reads");
    seen(&package.mapped(&mappings), &bytes)
}

const MESH: &str = "/Script/Engine/SkeletalMesh";
const MORPH: &str = "/Script/Engine/MorphTarget";
const TEXTURE: &str = "/Script/Engine/Texture2D";

#[test]
fn a_mesh_of_every_unreal_5_reads_its_buffers_where_each_level_keeps_them() {
    for of @ (engine, _, filed) in FIVES {
        let mut kinds = vec![[FiveBuffers::Inline, FiveBuffers::Apart(0)], [FiveBuffers::Apart(0), FiveBuffers::Inline], [FiveBuffers::Gone, FiveBuffers::Inline]];
        kinds.extend((engine == Engine::Five6).then_some([FiveBuffers::Paid(1), FiveBuffers::Paid(1)]));
        for (buffers, cloth) in kinds.into_iter().flat_map(|kind| [(kind, 0), (kind, 2)]) {
            for skin in [FiveSkin::Bytes, FiveSkin::Wide, FiveSkin::Finer, FiveSkin::Varying] {
                if skin == FiveSkin::Finer && engine < Engine::Five2 {
                    continue;
                }
                let made = FiveMesh { engine, skin, buffers, cloth };
                let level = made.level_buffers();
                let paid = (0, level.len() as u64);
                let payloads = if engine < Engine::Five2 { vec![] } else { vec![(paid.0, paid.1, 0x1_0100, 0), (0, paid.1, 0x40, 0)] };
                holding(of, payloads, vec![(MESH, made.bytes(&[]))], |package, bytes| {
                    let mesh = SkeletalMesh::read(package, bytes).unwrap_or_else(|e| panic!("{made:?}: {e}")).expect("a mesh");
                    // A container's package names the ones it imports itself from 5.3 on, and a pak's always.
                    let material = (engine >= Engine::Five3 || filed.is_some()).then(|| "/Game/Body/MI_Hair".to_string());
                    assert_eq!(mesh.slots, [Slot { name: "MI_Hair".into(), material }, Slot { name: "MI_Face".into(), material: None }]);
                    assert_eq!(mesh.skeleton.iter().map(|bone| (&bone.name[..], bone.parent, bone.pose.translation[2])).collect::<Vec<_>>(), [("Root", None, 0.0), ("Head", Some(0), 10.0)]);
                    for (lod, place) in mesh.lods.iter().zip(buffers) {
                        let [section, none] = &lod.sections[..] else { panic!("two sections") };
                        assert_eq!((none.slot, none.count), (0, 0));
                        assert_eq!((section.slot, section.count, section.vertices, &section.bones[..]), (1, 3, 3, &[0, 1][..]));
                        let read = lod.buffers(&Payloads { uexp: bytes, ubulk: Some(&level), uptnl: None }).expect("reads");
                        let Some(read) = read.filter(|_| place != FiveBuffers::Gone) else {
                            assert_eq!(place, FiveBuffers::Gone);
                            continue;
                        };
                        assert_eq!((read.vertices(), read.indices()), (3, &[2, 0, 1, 0, 0, 0][..]));
                        let moved = |vertex| read.influences(section, vertex).map(|i| (i.bone, i.weight)).collect::<Vec<_>>();
                        let whole = vec![(1, 65_535)];
                        let last = if skin == FiveSkin::Varying { vec![(1, 253 * 257), (0, 257), (0, 257)] } else { whole.clone() };
                        assert_eq!([moved(0), moved(2), moved(3)], [whole, last, vec![]], "{made:?}");
                    }
                    let apart = mesh.lods.iter().filter(|lod| matches!(lod.buffers(&Payloads { uexp: bytes, ubulk: None, uptnl: None }), Ok(None))).count();
                    assert_eq!(apart, buffers.iter().filter(|place| matches!(place, FiveBuffers::Apart(_) | FiveBuffers::Gone)).count());
                });
            }
        }
    }
}

#[test]
fn a_morph_target_reads_by_the_form_of_its_version_or_where_that_is_not_known_by_the_one_it_ends_in() {
    let moved = [(2, [1.0, 0.0, 0.0]), (0, [0.0, 0.5, 0.0])];
    let target = |moved: Option<Vec<_>>| MorphTarget { name: "Root".into(), entries: vec![2, 7], sections: vec![0], moved };
    let read = |engine, stated, morph: FiveMorph| {
        let mesh = FiveMesh { engine, skin: FiveSkin::Bytes, buffers: [FiveBuffers::Inline; 2], cloth: 0 };
        holding((engine, stated, None), vec![], vec![(MESH, mesh.bytes(&[2])), (MORPH, morph.bytes(0))], |package, bytes| SkeletalMesh::read(package, bytes).expect("reads").expect("a mesh").morphs(package, bytes, true))
    };
    let sourced = FiveMorph { sourced: true, ..PLAIN };
    let [uncooked, unpacked, packed] = [None, Some(false), Some(true)].map(|cooked| FiveMorph { cooked: Some(cooked), ..sourced });
    let forms = [(Engine::Five0, None, PLAIN), (Engine::Five3, None, PLAIN), (Engine::Five4, None, PLAIN), (Engine::Five4, None, sourced), (Engine::Five6, None, sourced), (Engine::Five6, None, uncooked), (Engine::Five6, None, unpacked), (Engine::Five6, None, packed), (Engine::Five4, Some(1012), PLAIN), (Engine::Five4, Some(1013), sourced), (Engine::Five6, Some(1017), sourced), (Engine::Five6, Some(1018), packed)];
    for (engine, stated, morph) in forms {
        assert_eq!(read(engine, stated, morph), Ok((vec![1, 0], vec![target(None)])), "{engine:?} {morph:?}");
        let empty = MorphTarget { entries: vec![], sections: vec![], ..target(None) };
        assert_eq!(read(engine, stated, FiveMorph { levels: 0, ..morph }), Ok((vec![0, 0], vec![empty])), "{engine:?} {morph:?}");
        assert_eq!(read(engine, stated, FiveMorph { moved: Some(moved), ..morph }), Ok((vec![1, 0], vec![target(Some(moved.to_vec()))])), "{engine:?} {morph:?}");
    }
    assert_eq!(read(Engine::Five4, Some(1012), sourced), Ok((vec![1, 0], vec![])), "of the version stated, whatever fits better");
    assert_eq!(read(Engine::Five4, None, packed), Err(Refused::Layout("a morph target")), "of neither release's form");
}

#[test]
fn a_morph_target_spoilt_past_its_first_level_keeps_its_count_whether_its_version_is_known_or_not() {
    let mesh = FiveMesh { engine: Engine::Five4, skin: FiveSkin::Bytes, buffers: [FiveBuffers::Inline; 2], cloth: 0 };
    let whole = FiveMorph { sourced: true, ..PLAIN }.bytes(0);
    // Six bytes cut its last text, and twelve end it where that text's length would begin.
    for (stated, cut) in [(None, 6), (None, 12), (Some(1013), 6), (Some(1013), 12)] {
        let morph = whole[..whole.len() - cut].to_vec();
        let read = holding((Engine::Five4, stated, None), vec![], vec![(MESH, mesh.bytes(&[2])), (MORPH, morph)], |package, bytes| SkeletalMesh::read(package, bytes).expect("reads").expect("a mesh").morphs(package, bytes, true));
        assert_eq!(read, Ok((vec![1, 0], vec![])), "{stated:?} {cut}");
    }
}

#[test]
fn a_level_whose_vertices_are_not_all_moved_by_bones_it_holds_or_past_what_a_mesh_keeps_is_refused() {
    let made = |skin| FiveMesh { engine: Engine::Five4, skin, buffers: [FiveBuffers::Apart(0); 2], cloth: 0 };
    let read = |skin, spoil: &dyn Fn(&mut Vec<u8>)| {
        let mut level = made(skin).level_buffers();
        spoil(&mut level);
        holding((Engine::Five4, None, None), vec![(0, level.len() as u64, 0x1_0100, 0)], vec![(MESH, made(skin).bytes(&[]))], |package, bytes| {
            let mesh = SkeletalMesh::read(package, bytes).expect("reads").expect("a mesh");
            mesh.lods[0].buffers(&Payloads { uexp: bytes, ubulk: Some(&level), uptnl: None }).map(|read| read.is_some())
        })
    };
    let refused = Err(Refused::Layout("a level's skin"));
    // Its last vertex's lookup lies before nine bytes, and the count of lookups before all three.
    assert_eq!(read(FiveSkin::Varying, &|_| ()), Ok(true));
    assert_eq!(read(FiveSkin::Varying, &|level| { let at = level.len() - 9 - 3; level[at] = 0xff }), refused);
    assert_eq!(read(FiveSkin::Varying, &|level| { let at = level.len() - 9 - 12 - 4; level[at] = 2 }), refused);
    let stated = [6u32.to_le_bytes(), 3u32.to_le_bytes()].concat();
    assert_eq!(read(FiveSkin::Bytes, &|level| { let at = level.windows(8).rposition(|held| held == stated).expect("its counts"); level[at + 4] = 2 }), refused);
    let mut many = made(FiveSkin::Bytes).bytes(&[]);
    let at = many.windows(10).position(|held| held == [1, 0, 0, 0, 2, 0, 0, 0, 1, 0]).expect("its level count");
    many[at + 4] = 33;
    let read = holding((Engine::Five4, None, None), vec![], vec![(MESH, many)], |package, bytes| SkeletalMesh::read(package, bytes).map(|_| ()));
    assert_eq!(read, Err(Refused::Layout("a mesh's level count")));
}

#[test]
fn a_texture_of_every_unreal_5_finds_its_levels_by_its_packages_payloads_or_their_own_headers() {
    let stated = |flags: u32, len: u32, own: &[u8]| {
        let mut w = W::default();
        w.u32(flags).u32(len).u32(len).u64(3).0.extend(own);
        w.0
    };
    let numbered = |n: i32, own: &[u8]| [&n.to_le_bytes()[..], own].concat();
    for of @ (engine, ..) in FIVES {
        let levels = match engine {
            Engine::Five0 => vec![(64, stated(0x1_0100, 4, &[])), (32, stated(0x40, 2, &[8, 9]))],
            _ => vec![(64, numbered(1, &[])), (32, numbered(0, &[8, 9])), (16, numbered(-1, &[]))],
        };
        let payloads = if engine == Engine::Five0 { vec![] } else { vec![(0, 2, 0x40, 0), (3, 4, 0x1_0100, 0)] };
        let kept: &[Option<bool>] = match engine {
            Engine::Five0 => &[None],
            // Two releases share this one's version.
            Engine::Five2 | Engine::Five3 => &[None, Some(true)],
            _ => &[Some(true)],
        };
        for (&kept, copied) in kept.iter().flat_map(|kept| [(kept, false), (kept, engine >= Engine::Five4)]) {
            holding(of, payloads.clone(), vec![(TEXTURE, five_texture(kept, copied, &levels))], |package, bytes| {
                let texture = Texture::read(package, bytes).unwrap_or_else(|e| panic!("{engine:?} {kept:?}: {e}")).expect("a texture");
                assert_eq!((&texture.format[..], texture.srgb, texture.levels.len(), texture.levels[0].place, texture.levels[1].width), ("PF_BC7", false, levels.len(), Place::Ubulk(3, 4), 32));
                let payloads = Payloads { uexp: bytes, ubulk: Some(&[0, 0, 0, 1, 2, 3, 4]), uptnl: None };
                let mut unprep = Unprep::default();
                let mut level = |n| texture.level(n, &payloads, &mut unprep).expect("in range").map(<[u8]>::to_vec);
                assert_eq!([level(0), level(1)], [Some(vec![1, 2, 3, 4]), Some(vec![8, 9])]);
            });
        }
    }
    let read = |data| holding((Engine::Five4, None, None), vec![], vec![(TEXTURE, data)], Texture::read);
    assert_eq!(read(five_texture(Some(false), false, &[(64, vec![])])), Err(Refused::Layout("a texture whose levels another object keeps")));
    // A flag of none before a name past the first reads as the first name, of that number.
    assert_eq!(holding((Engine::Five3, None, None), vec![], vec![(TEXTURE, five_texture(Some(false), false, &[(64, vec![])]))], Texture::read), Err(Refused::Layout("a texture whose levels another object keeps")));
    let mut derived = five_texture(Some(true), false, &[]);
    let at = derived.windows(9).position(|held| held[..4] == 6u32.to_le_bytes() && held[4..8] == [0; 4]).expect("its format") + 16;
    derived[at] = 1;
    assert_eq!(read(derived), Err(Refused::Layout("a texture whose levels are not cooked")));
}
