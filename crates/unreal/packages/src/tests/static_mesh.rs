// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::borrow::Cow;

use urtext_unreal_fixtures::{five_mappings, scripts, Bundle, Engine, Held, Shown, StillBuffers, StillMesh, FIVE_NAMES, STILL_DEPARTS};

use crate::static_mesh::settled;
use crate::vertices::half;
use super::held;
use crate::{Departures, Lod, Mappings, Header, Package, Payloads, Place, Refused, Scripts, Section, Shared, SkeletalMesh, Slot, StaticMesh};

// Every release: the shape of its header, the version it states, and the first other that shape could be of.
const RELEASES: [(Option<u8>, Engine, i32); 10] = [
    (None, Engine::Four, 522),
    (Some(0), Engine::Five0, 1004),
    (Some(1), Engine::Five0, 1008),
    (Some(2), Engine::Five2, 1009),
    (Some(3), Engine::Five3, 1009),
    (Some(4), Engine::Five4, 1012),
    (Some(5), Engine::Five4, 1013),
    (Some(6), Engine::Five6, 1017),
    (Some(7), Engine::Five6, 1018),
    (Some(8), Engine::Five6, 1018),
];

fn departing(unstated: Option<i32>) -> Departures {
    let [bodies_apart, level_distances] = STILL_DEPARTS.map(|named| Some(Cow::Borrowed(named)));
    Departures { unstated, bodies_apart, level_distances, listed_sections: true, sparse_distances: true, ..Departures::STOCK }
}

fn holding<T>(engine: Engine, departures: &Departures, mesh: Vec<u8>, len: u64, seen: impl FnOnce(&Package) -> T) -> T {
    const CLASS: &str = "/Script/Engine/StaticMesh";
    let (five, names, load) = scripts(&["/Script/Engine", CLASS]);
    let scripts = if engine == Engine::Four { Scripts::read_apart(&names, &load) } else { Scripts::read(&five) }.expect("reads");
    let bundle = Bundle {
        engine,
        names: FIVE_NAMES.to_vec(),
        flags: 0x2000,
        packages: vec!["/Game/Body/MI_Hair"],
        imports: vec![Held::Package(0, "MI_Hair")],
        exports: vec![Shown { name: "Root", outer: Held::Nothing, class: Held::Script(CLASS), public: None, flags: 0, data: mesh }],
        payloads: if engine < Engine::Five2 { vec![] } else { vec![(0, len, 0x1_0100, 0)] },
        ..Bundle::default()
    };
    let bytes = bundle.bytes();
    let package = Header::in_container(&bytes, Shared { scripts: Some(&scripts), imported: None }, departures).expect("reads");
    let mappings = Mappings::read(&five_mappings().bytes()).expect("reads");
    seen(&Package::new(package.with_mappings(&mappings), &bytes))
}

fn read(engine: Engine, departures: &Departures, mesh: &StillMesh) -> Result<Option<StaticMesh>, Refused> {
    holding(engine, departures, mesh.bytes(), mesh.level_buffers().len() as u64, |package| package.find(StaticMesh::read))
}

const PLACES: [StillBuffers; 4] = [StillBuffers::Inline, StillBuffers::Apart(0), StillBuffers::CookedOut, StillBuffers::Server];

#[test]
fn a_static_mesh_of_every_release_reads_its_slots_and_each_levels_sections_and_buffers_whether_its_version_is_known_or_not() {
    for (release, engine, version) in RELEASES {
        for (whole, without, departs) in [(false, 0, false), (true, 0, false), (true, 1, false), (true, 4, false), (true, 8, false), (false, 0, true), (true, 0, true)] {
            for stated in [None, Some(version)] {
                let made = StillMesh { whole, without, departing: departs, ..StillMesh::plain(release, &PLACES) };
                let departures = if departs { departing(stated) } else { Departures { unstated: stated, ..Departures::STOCK } };
                let level = made.level_buffers();
                holding(engine, &departures, made.bytes(), level.len() as u64, |package| {
                    let mesh = package.find(StaticMesh::read).unwrap_or_else(|e| panic!("{made:?} {stated:?}: {e}")).expect("a mesh");
                    let material = (engine >= Engine::Five3).then(|| "/Game/Body/MI_Hair".to_string());
                    assert_eq!(mesh.slots, [Slot { name: "MI_Hair".into(), material }, Slot { name: "MI_Face".into(), material: None }]);
                    assert_eq!((mesh.nanite, mesh.lods.len()), (whole && release.is_some(), 4));
                    mesh.lods.iter().zip(PLACES).for_each(|(lod, place)| level_reads(lod, place, whole, &Payloads { uexp: package.bytes(), ubulk: Some(&level), uptnl: None }));
                    assert_eq!(held(&mesh.lods[1], &Payloads { uexp: package.bytes(), ubulk: None, uptnl: None }).map(|read| read.is_some()), Ok(false));
                });
            }
        }
    }
}

fn level_reads(lod: &Lod, place: StillBuffers, whole: bool, payloads: &Payloads) {
    let section = |slot, count, vertices| Section { slot, first: 0, count, base_vertex: 0, vertices, bones: vec![] };
    assert_eq!(lod.sections, [section(1, 3, 3), section(0, 0, 0)]);
    assert_eq!(lod.place != Place::Absent, matches!(place, StillBuffers::Inline | StillBuffers::Apart(_)));
    let read = held(lod, payloads).expect("reads");
    assert_eq!(read.is_some(), lod.place != Place::Absent);
    let Some(read) = read else { return };
    assert_eq!((read.vertex_count(), read.index_size(), read.tangent_size(), read.uv_size(), read.uv_channels()), if whole { (3, 4, 8, 8, 2) } else { (3, 2, 4, 4, 1) });
    assert_eq!(read.indices(), if whole { &[2, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0][..] } else { &[2, 0, 1, 0, 0, 0] });
    assert_eq!(read.positions()[12..16], 1f32.to_le_bytes());
    let counted = |from: u8, count: usize| (0..count).map(|n| from.wrapping_add(n as u8)).collect::<Vec<u8>>();
    let (tangents, coordinates, colours) = if whole { (48, 48, 12) } else { (24, 12, 0) };
    assert_eq!([read.tangents(), read.uvs(), read.colours()], [counted(1, tangents), counted(101, coordinates), counted(201, colours)]);
    assert_eq!(read.influences(&lod.sections[0], 0).count(), 0);
    assert_eq!(read.section_indices(&lod.sections[0]).collect::<Vec<_>>(), [2, 1, 0]);
    assert_eq!((read.position(1), read.position(3)), (Some([1.0, 0.0, 0.0]), None));
    let (each, least) = if whole { (2, 32767.0) } else { (1, 127.0) };
    let turned = |from: usize| -> [f32; 4] { std::array::from_fn(|n| if whole { f32::from(i16::from_le_bytes([(from + 2 * n) as u8, (from + 2 * n + 1) as u8])) } else { (from + n) as f32 } / least) };
    assert_eq!((read.tangent(1), read.normal(1), read.normal(3)), (turned(1 + 8 * each).first_chunk().copied(), Some(turned(1 + 12 * each)), None));
    let texture = if whole { [f32::from_le_bytes([125, 126, 127, 128]), f32::from_le_bytes([129, 130, 131, 132])] } else { [half([105, 106]), half([107, 108])] };
    assert_eq!((read.uv(1, u32::from(whole)), read.uv(1, 2), read.uv(3, 0)), (Some(texture), None, None));
    assert_eq!(read.colour(2), whole.then_some([211, 210, 209, 212]));
}

#[test]
fn a_static_mesh_cooked_for_a_server_or_of_no_nanite_page_reads_and_is_not_drawn_by_nanite() {
    for (release, engine, version) in RELEASES {
        for (levels, pages) in [([StillBuffers::Server; 2], 1), ([StillBuffers::Inline; 2], 0)] {
            let made = StillMesh { whole: true, pages, ..StillMesh::plain(release, &levels) };
            let mesh = read(engine, &Departures { unstated: Some(version), ..Departures::STOCK }, &made).unwrap_or_else(|e| panic!("{made:?}: {e}")).expect("a mesh");
            assert_eq!((mesh.nanite, mesh.lods.len()), (false, 2), "{made:?}");
        }
    }
}

#[test]
fn a_static_mesh_that_does_not_end_where_its_object_does_is_refused_whether_its_version_is_known_or_not() {
    for (release, engine, version) in RELEASES {
        for stated in [None, Some(version)] {
            let more = [StillMesh::plain(release, &[StillBuffers::Inline]).bytes(), vec![0; 4]].concat();
            let read = holding(engine, &Departures { unstated: stated, ..Departures::STOCK }, more, 0, |package| package.find(StaticMesh::read));
            assert!(matches!(read, Err(Refused::Layout("a static mesh" | "a static mesh's end"))), "{release:?} {stated:?} {read:?}");
        }
    }
}

#[test]
fn a_static_mesh_two_releases_read_stands_where_both_read_it_alike_and_one_none_reads_is_refused_for_what_is_wrong() {
    let mesh = |nanite| Ok(StaticMesh { slots: vec![], lods: vec![], nanite });
    let [wind, end, short] = [Refused::unsupported("a mesh the wind moves"), Refused::Layout("a static mesh's end"), Refused::Short].map(Err);
    let settle = |readings: &[&Result<StaticMesh, Refused>]| settled(readings.iter().map(|&reading| reading.clone()));
    assert_eq!([settle(&[&mesh(true), &mesh(true)]), settle(&[&short, &mesh(true), &end])], [mesh(true), mesh(true)]);
    let unclear = Err(Refused::Layout("a static mesh"));
    assert_eq!([settle(&[&mesh(true), &mesh(false)]), settle(&[&short, &end])], [unclear.clone(), unclear]);
    assert_eq!([settle(&[&short, &wind, &end]), settle(&[&end, &end]), settle(&[&short])], [wind, end, short]);
}

#[test]
fn a_static_mesh_of_a_release_not_known_or_past_what_one_keeps_is_refused() {
    let stated = |unstated| Departures { unstated: Some(unstated), ..Departures::STOCK };
    let of = |levels| StillMesh::plain(None, &vec![StillBuffers::Inline; levels]);
    assert_eq!(read(Engine::Four, &stated(522), &of(8)).map(|read| read.expect("a mesh").lods.len()), Ok(8));
    assert_eq!(read(Engine::Four, &stated(522), &of(9)), Err(Refused::Layout("a mesh's level count")));
    assert_eq!(read(Engine::Four, &stated(518), &of(1)), Err(Refused::Version(518)));
    // The engine was of this version between two releases.
    assert_eq!(read(Engine::Five4, &stated(1014), &StillMesh::plain(Some(5), &[StillBuffers::Inline])), Err(Refused::Version(1014)));
}

// `bytes` with `word` written `past` bytes into the first of what `held` spells.
fn spoilt(mut bytes: Vec<u8>, held: &[u32], past: usize, word: u32) -> Vec<u8> {
    let held: Vec<u8> = held.iter().flat_map(|word| word.to_le_bytes()).collect();
    let at = bytes.windows(held.len()).position(|window| window == held).expect("the fixture writes it") + past;
    bytes[at..at + 4].copy_from_slice(&word.to_le_bytes());
    bytes
}

#[test]
fn a_static_mesh_not_cooked_or_moved_by_the_wind_or_of_more_slots_than_any_is_refused_as_such_by_every_release() {
    // Its last screen size, whether it moves in the wind and its slots' count, then its first material.
    let size = 0.25f32.to_bits();
    for (release, engine, version) in RELEASES.into_iter().filter(|(release, ..)| *release < Some(4) && release.is_some()) {
        let made = StillMesh::plain(release, &[StillBuffers::Inline]).bytes();
        let refused = |bytes| holding(engine, &Departures { unstated: Some(version), ..Departures::STOCK }, bytes, 0, |package| package.find(StaticMesh::read));
        let last = [1, size, 0, 2, u32::MAX];
        assert_eq!(refused(spoilt(made.clone(), &last, 8, 1)), Err(Refused::unsupported("a mesh the wind moves")), "{release:?}");
        assert_eq!(refused(spoilt(made.clone(), &last, 0, 0)), Err(Refused::unsupported("a screen size not cooked")), "{release:?}");
        let many = [spoilt(made, &last, 12, 4_097), vec![0; 4_097]].concat();
        assert_eq!(refused(many), Err(Refused::Layout("a mesh's slot count")), "{release:?}");
    }
    let mut raw = StillMesh::plain(None, &[StillBuffers::Inline]).bytes();
    let at = raw.windows(6).position(|held| held == [1, 0, 1, 0, 0, 0]).expect("whether it is cooked");
    raw[at + 2] = 0;
    assert_eq!(holding(Engine::Four, &Departures { unstated: Some(522), ..Departures::STOCK }, raw, 0, |package| package.find(StaticMesh::read)), Err(Refused::unsupported("a mesh not cooked")));
}

#[test]
fn a_static_mesh_whose_sections_or_buffers_do_not_agree_is_refused() {
    let made = |whole| StillMesh { whole, ..StillMesh::plain(Some(6), &[StillBuffers::Apart(0)]) };
    let read = |mesh: Vec<u8>, level: Vec<u8>| holding(Engine::Five6, &Departures { unstated: Some(1017), ..Departures::STOCK }, mesh, level.len() as u64, |package| {
        let mesh = package.find(StaticMesh::read)?.expect("a mesh");
        held(&mesh.lods[0], &Payloads { uexp: package.bytes(), ubulk: Some(&level), uptnl: None }).map(|read| read.is_some())
    });
    // A section: its slot, its first index, its triangles, its first vertex and its last. The first draws one, the second none.
    let mesh = |section: &[u32], past, word| read(spoilt(made(false).bytes(), section, past, word), made(false).level_buffers());
    let (one, none) = ([1, 0, 1, 0, 2, 1, 1], [0, 0, 0, 0, 0, 1, 1]);
    let buffers = Err(Refused::Layout("a level's buffers"));
    assert_eq!([mesh(&one, 16, 3), mesh(&one, 8, 2), mesh(&one, 4, 1), mesh(&one, 12, 1)], [buffers.clone(), buffers.clone(), buffers, Ok(true)]);
    assert_eq!([mesh(&one, 12, 3), mesh(&one, 0, 65_536), mesh(&one, 8, u32::MAX)], ["a section's vertices", "a section's slot", "a section's triangles"].map(|what| Err(Refused::Layout(what))));
    assert_eq!([mesh(&none, 12, u32::MAX), mesh(&none, 4, u32::MAX)], [Ok(true), Ok(true)], "one that draws nothing is held to nothing");
    let level = |whole, held: &[u32], past, word| read(made(whole).bytes(), spoilt(made(whole).level_buffers(), held, past, word));
    // Its channels, its vertices and whether its coordinates and its vectors are the longer ones, then the vectors' size and count.
    let (counts, plain) = ([2, 3, 1, 1, 16, 3], [1, 3, 0, 0, 8, 3]);
    let vertices = Err(Refused::Layout("a level's vertices"));
    assert_eq!([level(true, &counts, 4, 2), level(true, &counts, 0, 1), level(true, &counts, 0, 3), level(false, &plain, 0, 2)], [vertices.clone(), vertices.clone(), vertices.clone(), vertices.clone()]);
    assert_eq!(level(true, &counts, 12, 0), Err(Refused::Layout("an element's size")));
    // The flags of what a server left out lie before the channels.
    let mut stripped = made(false).level_buffers();
    let at = stripped.windows(6).position(|held| held == [1, 0, 1, 0, 0, 0]).expect("its flags");
    stripped[at] = 3;
    assert_eq!(read(made(false).bytes(), stripped), vertices);
    // Its indices: whether they are of four bytes, an element's size and how many there are.
    assert_eq!(level(true, &[1, 1, 12], 8, 11), Err(Refused::Layout("a level's indices")));
}

#[test]
fn a_level_of_another_count_of_positions_vectors_coordinates_or_colours_than_of_vertices_is_refused() {
    let read = |level: Vec<u8>| {
        let mesh = StillMesh { whole: true, ..StillMesh::plain(Some(6), &[StillBuffers::Apart(0)]) };
        holding(Engine::Five6, &Departures { unstated: Some(1017), ..Departures::STOCK }, mesh.bytes(), level.len() as u64, |package| {
            held(&package.find(StaticMesh::read).expect("reads").expect("a mesh").lods[0], &Payloads { uexp: package.bytes(), ubulk: Some(&level), uptnl: None }).map(|read| read.is_some())
        })
    };
    let level = StillMesh { whole: true, ..StillMesh::plain(Some(6), &[]) }.level_buffers();
    // Holding `held` of an array of three or six where `last` ends it.
    let holding = |size: usize, count: u32, last: &[u8], held: u32| {
        let end = level.windows(last.len()).position(|window| window == last).expect("its last") + last.len();
        let counted = end - size * count as usize - 4;
        assert_eq!(level[counted - 4..counted + 4], [(size as u32).to_le_bytes(), count.to_le_bytes()].concat());
        let more = vec![0; size * held.saturating_sub(count) as usize];
        [&level[..counted], &held.to_le_bytes(), &level[counted + 4..end - size * count.saturating_sub(held) as usize], &more, &level[end..]].concat()
    };
    let (position, vector, coordinate, colour) = ([&2f32.to_le_bytes()[..], &[0; 8]].concat(), [47, 48], [147, 148], [211, 212]);
    assert_eq!(read(holding(12, 3, &position, 3)), Ok(true));
    // Two coordinates a vertex: one vertex more is written only where they are odd in number.
    for (size, count, last, held) in [(12, 3, &position[..], 2), (16, 3, &vector, 2), (8, 6, &coordinate, 5), (8, 6, &coordinate, 8)] {
        assert_eq!(read(holding(size, count, last, held)), Err(Refused::Layout("a level's vertices")), "{held} of {size} bytes");
    }
    assert_eq!(read(holding(4, 3, &colour, 2)), Err(Refused::Layout("a level's colours")));
}

#[test]
fn a_static_meshs_buffers_say_nothing_of_how_far_a_morph_target_moves() {
    let made = StillMesh::plain(Some(6), &[StillBuffers::Inline]);
    holding(Engine::Five6, &Departures { unstated: Some(1017), ..Departures::STOCK }, made.bytes(), made.level_buffers().len() as u64, |package| {
        let mesh = package.find(StaticMesh::read).expect("reads").expect("a mesh");
        let level = made.level_buffers();
        let buffers = mesh.lods[0].buffers(&level).expect("reads");
        let skeletal = SkeletalMesh { slots: vec![], skeleton: vec![], lods: mesh.lods.clone(), morphs: vec![], number: 0 };
        assert_eq!(skeletal.morphs(package, Some(&buffers)), Err(Refused::unsupported("a morph target over a static mesh's buffers")));
    });
}
