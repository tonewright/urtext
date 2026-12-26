// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::held;
use crate::{Departures, Mappings, Moved, Movement, Header, Package, Payloads, Place, Refused, Scripts, Shared, SkeletalMesh, Slot, Texture, Unprep, Morphs};
use urtext_unreal_fixtures::{five_mappings, five_texture, scripts, Bundle, Engine, Filed, FiveBuffers, FiveCooked, FiveMesh, FiveMorph, FiveMoved, FiveSkin, Held, Payload, Shown, W, FIVE_NAMES};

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
const NEAR: &[FiveMoved] = &[(0, [0.0, 0.5, 0.0], [0.0; 3]), (2, [1.0, 0.0, 0.0], [0.0, 0.5, -1.0])];
// Of wide numbers and of several batches, the last turning no normal.
const FAR: &[FiveMoved] = &[(0, [-4_000_000.0, 0.25, 3_000_000.0], [-1.0, 0.125, 0.0]), (1, [0.0, 0.0, -3_999_999.0], [1.0, 0.0, 0.5]), (2, [-0.25, 1.5, 0.0], [0.0; 3])];

fn mesh(engine: Engine, skin: FiveSkin, buffers: [FiveBuffers; 2]) -> FiveMesh {
    FiveMesh { engine, skin, buffers, cloth: 0, coloured: false, moved: None }
}

fn moved(held: &[FiveMoved]) -> Vec<Moved> {
    held.iter().map(|&(vertex, by, normal)| Moved { vertex, by, normal }).collect()
}

// What `seen` makes of a nameless package holding `exports`, of a class and their bytes each, that states nothing.
fn holding<T>((engine, stated, filed): Of, payloads: Vec<Payload>, exports: Vec<(&'static str, Vec<u8>)>, seen: impl FnOnce(&Package) -> T) -> T {
    let (five, ..) = scripts(&["/Script/Engine", "/Script/Engine/SkeletalMesh", "/Script/Engine/MorphTarget", "/Script/Engine/Texture2D"]);
    let scripts = Scripts::read(&five).expect("reads");
    let shown = |(class, data)| Shown { name: "Root", outer: if class == MORPH { Held::Export(0) } else { Held::Nothing }, class: Held::Script(class), public: None, flags: 0, data };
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
        return seen(&Package::new(Header::read(&uasset, &departures).expect("reads").with_mappings(&mappings), &uexp));
    }
    let bytes = bundle.bytes();
    let package = Header::in_container(&bytes, Shared { scripts: Some(&scripts), imported: None }, &departures).expect("reads");
    seen(&Package::new(package.with_mappings(&mappings), &bytes))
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
                let made = FiveMesh { cloth, ..mesh(engine, skin, buffers) };
                let level = made.level_buffers(true);
                let paid = (0, level.len() as u64);
                let payloads = if engine < Engine::Five2 { vec![] } else { vec![(paid.0, paid.1, 0x1_0100, 0), (0, paid.1, 0x40, 0)] };
                holding(of, payloads, vec![(MESH, made.bytes(&[]))], |package| {
                    let mesh = package.find(SkeletalMesh::read).unwrap_or_else(|e| panic!("{made:?}: {e}")).expect("a mesh");
                    // A container's package names the ones it imports itself from 5.3 on, and a pak's always.
                    let material = (engine >= Engine::Five3 || filed.is_some()).then(|| "/Game/Body/MI_Hair".to_string());
                    assert_eq!(mesh.slots, [Slot { name: "MI_Hair".into(), material }, Slot { name: "MI_Face".into(), material: None }]);
                    assert_eq!(mesh.skeleton.iter().map(|bone| (&bone.name[..], bone.parent, bone.pose.translation[2])).collect::<Vec<_>>(), [("Root", None, 0.0), ("Head", Some(0), 10.0)]);
                    for (lod, place) in mesh.lods.iter().zip(buffers) {
                        let [section, none] = &lod.sections[..] else { panic!("two sections") };
                        assert_eq!((none.slot, none.count), (0, 0));
                        assert_eq!((section.slot, section.count, section.vertices, &section.bones[..]), (1, 3, 3, &[0, 1][..]));
                        let read = held(lod, &Payloads { uexp: package.bytes(), ubulk: Some(&level), uptnl: None }).expect("reads");
                        let Some(read) = read.filter(|_| place != FiveBuffers::Gone) else {
                            assert_eq!(place, FiveBuffers::Gone);
                            continue;
                        };
                        assert_eq!((read.vertex_count(), read.indices()), (3, &[2, 0, 1, 0, 0, 0][..]));
                        let moved = |vertex| read.influences(section, vertex).map(|i| (i.bone, i.weight)).collect::<Vec<_>>();
                        let whole = vec![(1, 65_535)];
                        let last = if skin == FiveSkin::Varying { vec![(1, 253 * 257), (0, 257), (0, 257)] } else { whole.clone() };
                        assert_eq!([moved(0), moved(2), moved(3)], [whole, last, vec![]], "{made:?}");
                    }
                    let apart = mesh.lods.iter().filter(|lod| matches!(held(lod, &Payloads { uexp: package.bytes(), ubulk: None, uptnl: None }), Ok(None))).count();
                    assert_eq!(apart, buffers.iter().filter(|place| matches!(place, FiveBuffers::Apart(_) | FiveBuffers::Gone)).count());
                });
            }
        }
    }
}

// A morph target's name, how many vertices it moves a level, the sections, and how far it moves each.
type Target = (String, Vec<u32>, Vec<i32>, Option<Vec<Moved>>);

// What the targets of `made` read as, those `morphs` make, `asked` the level whose movement they keep.
fn targets(of: Of, made: &FiveMesh, morphs: &[FiveMorph], asked: Option<usize>) -> Result<(Vec<u32>, Vec<Target>), Refused> {
    let level = made.level_buffers(true);
    let payloads = if of.0 < Engine::Five2 { vec![] } else { vec![(0, level.len() as u64, 0x1_0100, 0), (0, level.len() as u64, 0x40, 0)] };
    let listed: Vec<i32> = (0..morphs.len() as i32).map(|n| n + 2).collect();
    let exports = std::iter::once((MESH, made.bytes(&listed))).chain(morphs.iter().map(|morph| (MORPH, morph.bytes(0)))).collect();
    holding(of, payloads, exports, |package| {
        let mesh = package.find(SkeletalMesh::read).expect("reads").expect("a mesh");
        let buffers = asked.map(|asked| held(&mesh.lods[asked], &Payloads { uexp: package.bytes(), ubulk: Some(&level), uptnl: None }).expect("reads").expect("buffers"));
        let Morphs { moving: keys, targets } = mesh.morphs(package, buffers.as_ref())?;
        let kept = |moved: &Movement| {
            let held: Vec<Moved> = moved.iter().collect();
            assert_eq!((moved.len(), moved.is_empty(), moved.iter().len()), (held.len(), held.is_empty(), held.len()));
            held
        };
        Ok((keys, targets.into_iter().map(|target| (target.name, target.entries, target.sections, target.moved.as_ref().map(kept))).collect()))
    })
}

#[test]
fn a_morph_target_reads_by_the_form_of_its_version_or_where_that_is_not_known_by_the_one_it_ends_in() {
    let target = |moved| ("Root".to_string(), vec![2, 7], vec![0], moved);
    let read = |engine, stated, morph| targets((engine, stated, None), &mesh(engine, FiveSkin::Bytes, [FiveBuffers::Inline; 2]), &[morph], Some(0));
    let sourced = FiveMorph { sourced: true, ..PLAIN };
    let [uncooked, unpacked, packed] = [FiveCooked::Not, FiveCooked::Loose, FiveCooked::Packed { moved: NEAR, close: true, unit: 1 }].map(|cooked| FiveMorph { cooked: Some(cooked), ..sourced });
    let forms = [(Engine::Five0, None, PLAIN), (Engine::Five3, None, PLAIN), (Engine::Five4, None, PLAIN), (Engine::Five4, None, sourced), (Engine::Five6, None, sourced), (Engine::Five6, None, uncooked), (Engine::Five6, None, unpacked), (Engine::Five6, None, packed), (Engine::Five4, Some(1012), PLAIN), (Engine::Five4, Some(1013), sourced), (Engine::Five6, Some(1017), sourced), (Engine::Five6, Some(1018), packed)];
    for (engine, stated, morph) in forms {
        let kept = matches!(morph.cooked, Some(FiveCooked::Packed { .. })).then(|| moved(NEAR));
        assert_eq!(read(engine, stated, morph), Ok((vec![1, 0], vec![target(kept)])), "{engine:?} {morph:?}");
        let empty = ("Root".to_string(), vec![], vec![], Some(vec![]));
        assert_eq!(read(engine, stated, FiveMorph { levels: 0, ..morph }), Ok((vec![0, 0], vec![empty])), "{engine:?} {morph:?}");
        let own = ("Root".to_string(), vec![2, 3], vec![0], Some(moved(NEAR)));
        assert_eq!(read(engine, stated, FiveMorph { moved: Some([NEAR, FAR]), ..morph }), Ok((vec![1, 0], vec![own])), "{engine:?} {morph:?}");
    }
    for (close, unit, kept) in [(true, 1, true), (false, 8, true), (false, 32, true), (true, 8, false), (false, 1, false)] {
        let morph = FiveMorph { cooked: Some(FiveCooked::Packed { moved: FAR, close, unit }), ..sourced };
        assert_eq!(read(Engine::Five6, Some(1018), morph), Ok((vec![1, 0], vec![("Root".to_string(), vec![3, 7], vec![0], kept.then(|| moved(FAR)))])), "{close} {unit}");
    }
    assert_eq!(read(Engine::Five4, Some(1012), sourced), Ok((vec![1, 0], vec![])), "of the version stated, whatever fits better");
    assert_eq!(read(Engine::Five4, None, packed), Err(Refused::Layout("a morph target")), "of neither release's form");
}

#[test]
fn movement_packed_for_the_graphics_card_is_found_past_all_a_level_keeps_before_it() {
    let read = |of: Of, made: FiveMesh, asked| {
        let version = of.1.or(of.2).unwrap_or(if of.0 == Engine::Five6 { 1017 } else { 0 });
        let morph = FiveMorph { sourced: version >= 1013, cooked: (version >= 1018).then_some(FiveCooked::Loose), ..PLAIN };
        targets(of, &made, &[morph; 3], asked).map(|(_, targets)| targets.into_iter().map(|target| target.3).collect::<Vec<_>>())
    };
    for of @ (engine, ..) in FIVES {
        for buffers in [FiveBuffers::Inline, FiveBuffers::Apart(0)].into_iter().chain((engine == Engine::Five6).then_some(FiveBuffers::Paid(1))) {
            for (skin, cloth, coloured) in [(FiveSkin::Bytes, 0, false), (FiveSkin::Varying, 2, true)] {
                let made = FiveMesh { cloth, coloured, moved: Some(&[NEAR, &[], FAR]), ..mesh(engine, skin, [buffers; 2]) };
                assert_eq!(read(of, made, Some(1)), Ok(vec![Some(moved(NEAR)), Some(vec![]), Some(moved(FAR))]), "{of:?} {made:?}");
                assert_eq!(read(of, FiveMesh { moved: None, ..made }, Some(1)), Ok(vec![None; 3]), "none was packed");
                assert_eq!(read(of, made, None), Ok(vec![None; 3]), "none was asked for");
            }
        }
    }
}

#[test]
fn movement_packed_for_the_graphics_card_of_other_targets_or_vertices_than_its_mesh_has_is_refused() {
    let of = (Engine::Five4, Some(1012), None);
    let made = |moved| FiveMesh { moved: Some(moved), ..mesh(Engine::Five4, FiveSkin::Bytes, [FiveBuffers::Inline; 2]) };
    let read = |moved, asked| targets(of, &made(moved), &[PLAIN], Some(asked)).err();
    let refused = Some(Refused::Layout("a morph target's packed movement"));
    assert_eq!([read(&[NEAR, NEAR], 0), read(&[&[(3, [1.0; 3], [0.0; 3])]], 0)], [refused.clone(), refused.clone()]);
    assert_eq!([read(&[FAR], 0), read(&[FAR], 1)], [Some(Refused::Layout("a morph target's vertices")), None], "more than the target says it moves");
}

#[test]
fn a_target_keeps_how_far_it_moves_the_level_asked_but_a_vertex_that_level_does_not_hold() {
    const STRAY: &[FiveMoved] = &[(3, [9.0; 3], [9.0; 3]), NEAR[0], (u32::MAX, [9.0; 3], [9.0; 3]), NEAR[1]];
    let read = |asked| targets((Engine::Five4, Some(1012), None), &mesh(Engine::Five4, FiveSkin::Bytes, [FiveBuffers::Inline; 2]), &[FiveMorph { moved: Some([STRAY, FAR]), ..PLAIN }, FiveMorph { moved: Some([FAR, STRAY]), ..PLAIN }], Some(asked));
    let target = |entries: [u32; 2], held| ("Root".to_string(), entries.to_vec(), vec![0], Some(moved(held)));
    assert_eq!(read(0), Ok((vec![2, 0], vec![target([4, 3], NEAR), target([3, 4], FAR)])));
    assert_eq!(read(1), Ok((vec![2, 0], vec![target([4, 3], FAR), target([3, 4], NEAR)])));
}

#[test]
fn what_a_target_packs_that_does_not_read_is_refused_only_where_it_is_asked_for() {
    const PAST: &[FiveMoved] = &[(3, [1.0; 3], [0.0; 3])];
    let morph = FiveMorph { sourced: true, cooked: Some(FiveCooked::Packed { moved: PAST, close: true, unit: 1 }), ..PLAIN };
    let read = |asked| targets((Engine::Five6, Some(1018), None), &mesh(Engine::Five6, FiveSkin::Bytes, [FiveBuffers::Inline; 2]), &[morph; 2], asked).map(|(keys, targets)| (keys, targets.len()));
    assert_eq!([read(None), read(Some(0))], [Ok((vec![2, 0], 2)), Err(Refused::Layout("a morph target's packed movement"))]);
}

#[test]
fn a_morph_target_spoilt_past_its_first_level_keeps_its_count_whether_its_version_is_known_or_not() {
    let mesh = mesh(Engine::Five4, FiveSkin::Bytes, [FiveBuffers::Inline; 2]);
    let whole = FiveMorph { sourced: true, ..PLAIN }.bytes(0);
    // Six bytes cut its last text, and twelve end it where that text's length would begin.
    for (stated, cut) in [(None, 6), (None, 12), (Some(1013), 6), (Some(1013), 12)] {
        let morph = whole[..whole.len() - cut].to_vec();
        let read = holding((Engine::Five4, stated, None), vec![], vec![(MESH, mesh.bytes(&[2])), (MORPH, morph)], |package| package.find(SkeletalMesh::read).expect("reads").expect("a mesh").morphs(package, None).map(|read| (read.moving, read.targets.len())));
        assert_eq!(read, Ok((vec![1, 0], 0)), "{stated:?} {cut}");
    }
}

#[test]
fn a_level_whose_vertices_are_not_all_moved_by_bones_it_holds_or_past_what_a_mesh_keeps_is_refused() {
    let made = |skin| mesh(Engine::Five4, skin, [FiveBuffers::Apart(0); 2]);
    let read = |skin, spoil: &dyn Fn(&mut Vec<u8>)| {
        let mut level = made(skin).level_buffers(true);
        spoil(&mut level);
        holding((Engine::Five4, None, None), vec![(0, level.len() as u64, 0x1_0100, 0)], vec![(MESH, made(skin).bytes(&[]))], |package| {
            let mesh = package.find(SkeletalMesh::read).expect("reads").expect("a mesh");
            held(&mesh.lods[0], &Payloads { uexp: package.bytes(), ubulk: Some(&level), uptnl: None }).map(|read| read.is_some())
        })
    };
    let refused = Err(Refused::Layout("a level's skin"));
    // Where the lookups are counted: three of four bytes each, the first of one bone at the start.
    let looked = |level: &[u8]| level.windows(12).position(|held| held == [4, 0, 0, 0, 3, 0, 0, 0, 1, 0, 0, 0]).expect("its lookups") + 4;
    assert_eq!(read(FiveSkin::Varying, &|_| ()), Ok(true));
    assert_eq!(read(FiveSkin::Varying, &|level| { let at = looked(level) + 4 + 2 * 4 + 1; level[at] = 0xff }), refused);
    assert_eq!(read(FiveSkin::Varying, &|level| { let at = looked(level); level[at] = 2 }), refused);
    let stated = [6u32.to_le_bytes(), 3u32.to_le_bytes()].concat();
    assert_eq!(read(FiveSkin::Bytes, &|level| { let at = level.windows(8).rposition(|held| held == stated).expect("its counts"); level[at + 4] = 2 }), refused);
    let mut many = made(FiveSkin::Bytes).bytes(&[]);
    let at = many.windows(10).position(|held| held == [1, 0, 0, 0, 2, 0, 0, 0, 1, 0]).expect("its level count");
    many[at + 4] = 33;
    let read = holding((Engine::Five4, None, None), vec![], vec![(MESH, many)], |package| package.find(SkeletalMesh::read).map(|_| ()));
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
            holding(of, payloads.clone(), vec![(TEXTURE, five_texture(kept, copied, &levels))], |package| {
                let texture = package.find(Texture::read).unwrap_or_else(|e| panic!("{engine:?} {kept:?}: {e}")).expect("a texture");
                assert_eq!((&texture.format[..], texture.srgb, texture.levels.len(), texture.levels[0].place, texture.levels[1].width), ("PF_BC7", false, levels.len(), Place::Ubulk(3, 4), 32));
                let payloads = Payloads { uexp: package.bytes(), ubulk: Some(&[0, 0, 0, 1, 2, 3, 4]), uptnl: None };
                let mut unprep = Unprep::default();
                let mut level = |n: usize| payloads.at(texture.levels[n].place).expect("in range").map(|bytes| texture.levels[n].pixels(bytes, &mut unprep).expect("in range").to_vec());
                assert_eq!([level(0), level(1)], [Some(vec![1, 2, 3, 4]), Some(vec![8, 9])]);
            });
        }
    }
    let read = |data| holding((Engine::Five4, None, None), vec![], vec![(TEXTURE, data)], |package| package.find(Texture::read));
    assert_eq!(read(five_texture(Some(false), false, &[(64, vec![])])), Err(Refused::unsupported("a texture whose levels another object keeps")));
    // A flag of none before a name past the first reads as the first name, of that number.
    assert_eq!(holding((Engine::Five3, None, None), vec![], vec![(TEXTURE, five_texture(Some(false), false, &[(64, vec![])]))], |package| package.find(Texture::read)), Err(Refused::unsupported("a texture whose levels another object keeps")));
    let mut derived = five_texture(Some(true), false, &[]);
    let at = derived.windows(9).position(|held| held[..4] == 6u32.to_le_bytes() && held[4..8] == [0; 4]).expect("its format") + 16;
    derived[at] = 1;
    assert_eq!(read(derived), Err(Refused::unsupported("a texture whose levels are not cooked")));
}
