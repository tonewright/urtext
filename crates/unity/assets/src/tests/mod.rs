// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

mod animation;
mod material;
mod texture;

use urtext_cursor::Refused;
use urtext_trees::{Struct, Tree, Trees};
use urtext_unity_fixtures::{clip_layout, game_object, skinned_renderer, transform, MadeMesh, MODEL};

use crate::{Attribute, Data, GameObject, Influence, Mesh, NumberFormat, Pose, Skeleton, SkinnedRenderer, Stream, Topology, Transform, Vertices};

// Reads what `read` makes of an object of `class`, stored as the fixtures make it once `from` in the layout is `to`.
fn with<R>(class: i32, bytes: &[u8], [from, to]: [&str; 2], read: impl FnOnce(&Struct) -> R) -> R {
    let (trees, layouts) = (Trees::default(), [MODEL, &clip_layout(false)].concat());
    assert!(layouts.contains(from), "{from}");
    let kinds = trees.supply(&layouts.replace(from, to)).expect("are layouts");
    let kind = kinds.iter().find(|supplied| supplied.kind.class == class).expect("is one of them").kind;
    let tree: std::sync::Arc<Tree> = trees.get(&kind).expect("is supplied");
    let object = tree.object(bytes).expect("fits");
    read(&object)
}

fn mesh<R>(made: &MadeMesh, read: impl FnOnce(Result<Mesh, Refused>) -> R) -> R {
    with(Mesh::CLASSES[0], &made.bytes(), ["Mesh", "Mesh"], |object| read(Mesh::read(object).map(|mesh| mesh.expect("is a mesh"))))
}

fn refused(made: &MadeMesh) -> Refused {
    mesh(made, |read| read.expect_err("is refused"))
}

fn floats(floats: &[f32]) -> Vec<u8> {
    floats.iter().flat_map(|float| float.to_le_bytes()).collect()
}

fn words(words: &[u16]) -> Vec<u8> {
    words.iter().flat_map(|word| word.to_le_bytes()).collect()
}

// Two vertices: a position in one stream, and in another a normal of three halves with room for a fourth, and weights.
fn hat() -> MadeMesh {
    let mut channels = vec![[0; 4]; 14];
    (channels[0], channels[1]) = ([0, 0, 0, 3], [1, 0, 1, 3 << 4 | 4]);
    (channels[12], channels[13]) = ([1, 8, 4, 2], [1, 12, 8, 2]);
    let mut data = floats(&[1.0, 2.0, 3.0, -1.0, -2.0, -3.0]);
    data.resize(32, 0xee);
    data.extend(words(&[0x3c00, 0xbc00, 0x3800, 0, 65535, 0, 5, 6]));
    data.extend(words(&[0, 0, 0x4000, 0, 13107, 52428, 1, 0]));
    MadeMesh { vertices: 2, channels, data, sections: vec![[0, 3, 0, 0, 0, 2]], indices: words(&[0, 1, 0]), ..MadeMesh::default() }
}

#[test]
fn a_vertex_is_read_from_the_streams_its_numbers_lie_in() {
    let influence = |bone, weight| Influence { bone, weight };
    mesh(&hat(), |hat| {
        let hat = hat.expect("reads");
        let Data::Held(bytes) = hat.data else { panic!("the vertices lie elsewhere") };
        let vertices = hat.vertices(bytes).expect("are enough");
        assert_eq!((hat.name, hat.vertex_count(), vertices.count()), ("Hat", 2, 2));
        assert_eq!([0, 1, 2].map(|n| vertices.position(n)), [Some([1.0, 2.0, 3.0]), Some([-1.0, -2.0, -3.0]), None]);
        assert_eq!([0, 1].map(|n| vertices.normal(n)), [Some([1.0, -1.0, 0.5]), Some([0.0, 0.0, 2.0])]);
        let influences = |n| vertices.influences(n).collect::<Vec<_>>();
        assert_eq!([influences(0), influences(1), influences(2)], [vec![influence(5, 1.0)], vec![influence(1, 0.2), influence(0, 0.8)], vec![]]);
        assert!(vertices.channel(Attribute::Tangent).is_none() && vertices.channel(Attribute::Uv(8)).is_none());
        assert_eq!(hat.vertices(&bytes[..bytes.len() - 1]).err(), Some(Refused::Malformed("m_VertexData")));
    });
}

#[test]
fn a_stream_has_the_bytes_of_every_vertex_and_says_what_they_are() {
    // Three bytes a vertex, padded to four. The second stream is not used, and the bones of the third lie before its coordinates.
    let mut channels = vec![[0; 4]; 14];
    (channels[0], channels[4], channels[11], channels[13]) = ([0, 0, 6, 3], [2, 4, 1, 2], [3, 0, 6, 1], [2, 0, 6, 4]);
    let made = MadeMesh { vertices: 3, channels, data: (0..76).collect(), ..MadeMesh::default() };
    let stream = |attributes: &[Attribute], bytes| Stream { attributes: attributes.to_vec(), bytes };
    mesh(&made, |mesh| {
        let mesh = mesh.expect("reads");
        let streams: Vec<_> = mesh.vertices(&made.data).expect("are enough").streams().collect();
        let (places, bones, last) = (&made.data[..12], &made.data[16..40], &made.data[48..60]);
        assert_eq!(streams, [stream(&[Attribute::Position], places), stream(&[Attribute::Uv(0), Attribute::Bones], bones), stream(&[Attribute::Uv(7)], last)]);
        assert_eq!(mesh.vertices(&made.data[..59]).err(), Some(Refused::Malformed("m_VertexData")));
    });
}

#[test]
fn a_vertex_with_one_bone_and_no_weight_moves_with_it() {
    let mut channels = vec![[0; 4]; 14];
    channels[13] = [0, 0, 10, 1];
    let made = MadeMesh { vertices: 1, channels, data: 9u32.to_le_bytes().to_vec(), ..MadeMesh::default() };
    let influences = |vertices: Vertices| vertices.influences(0).collect::<Vec<_>>();
    assert_eq!(mesh(&made, |mesh| influences(mesh.expect("reads").vertices(&made.data).expect("are enough"))), [Influence { bone: 9, weight: 1.0 }]);
}

#[test]
fn the_bones_of_a_vertex_are_whole_numbers_of_any_size() {
    for (format, data) in [(6, vec![5, 9]), (8, words(&[5, 9])), (10, [5u32, 9].map(u32::to_le_bytes).concat())] {
        let mut channels = vec![[0; 4]; 14];
        channels[13] = [0, 0, format, 2];
        let read = |channels: &Vec<[u8; 4]>, data: &[u8]| {
            let made = MadeMesh { vertices: 1, channels: channels.clone(), data: data.to_vec(), ..MadeMesh::default() };
            mesh(&made, |mesh| mesh.expect("reads").vertices(&made.data).expect("are enough").influences(0).map(|influence| (influence.bone, influence.weight)).collect::<Vec<_>>())
        };
        let mut data = [data, vec![0; 4]].concat();
        data.resize(data.len().next_multiple_of(4), 0);
        assert_eq!(read(&channels, &data), [(5, 1.0)], "without weights, the first bone alone moves it");
        let at = data.len() as u8;
        channels[12] = [0, at, 2, 2];
        assert_eq!(read(&channels, &[data, vec![51, 204, 0, 0]].concat()), [(5, 0.2), (9, 0.8)]);
    }
}

#[test]
fn the_other_numbers_of_a_vertex_have_names() {
    let mut channels = vec![[0; 4]; 14];
    (channels[2], channels[3], channels[5]) = ([0, 0, 3, 4], [0, 4, 2, 4], [0, 8, 1, 2]);
    let made = MadeMesh { vertices: 1, channels, data: [vec![127, 0, 0, 0x81, 255, 0, 51, 255], words(&[0x3800, 0x3c00])].concat(), ..MadeMesh::default() };
    mesh(&made, |mesh| {
        let vertices = mesh.expect("reads").vertices(&made.data).expect("are enough");
        assert_eq!((vertices.tangent(0), vertices.colour(0)), (Some([1.0, 0.0, 0.0, -1.0]), Some([1.0, 0.0, 0.2, 1.0])));
        assert_eq!([(0, 1), (0, 0), (1, 1)].map(|(n, set)| vertices.uv(n, set)), [Some([0.5, 1.0]), None, None]);
    });
}

#[test]
fn every_format_of_a_number_is_read() {
    let formats = [
        (NumberFormat::Float32, floats(&[0.25, -8.0]), [0.25, -8.0]),
        (NumberFormat::Float16, words(&[0x0001, 0xfbff]), [5.9604645e-8, -65504.0]),
        (NumberFormat::Unorm8, vec![255, 51, 0, 0], [1.0, 0.2]),
        (NumberFormat::Snorm8, vec![127, 0x80, 0, 0], [1.0, -1.0]),
        (NumberFormat::Unorm16, words(&[65535, 13107]), [1.0, 0.2]),
        (NumberFormat::Snorm16, words(&[32767, 0x8000]), [1.0, -1.0]),
        (NumberFormat::Uint8, vec![200, 3, 0, 0], [200.0, 3.0]),
        (NumberFormat::Sint8, vec![0xff, 3, 0, 0], [-1.0, 3.0]),
        (NumberFormat::Uint16, words(&[60000, 3]), [60000.0, 3.0]),
        (NumberFormat::Sint16, words(&[0xffff, 3]), [-1.0, 3.0]),
        (NumberFormat::Uint32, [70000u32, 3].map(u32::to_le_bytes).concat(), [70000.0, 3.0]),
        (NumberFormat::Sint32, [-70000i32, 3].map(i32::to_le_bytes).concat(), [-70000.0, 3.0]),
    ];
    for (n, (format, data, [x, y])) in formats.into_iter().enumerate() {
        // Each number is in the second vertex, the first of which is of zeros.
        let made = MadeMesh { vertices: 2, channels: vec![[0, 0, n as u8, 2]], data: [vec![0; data.len()], data].concat(), ..MadeMesh::default() };
        mesh(&made, |mesh| {
            let channel = mesh.expect("reads").vertices(&made.data).expect("are enough").channel(Attribute::Position).expect("has positions");
            assert_eq!((channel.format(), channel.components(), channel.floats(1)), (format, 2, Some([x, y, 0.0, 0.0])));
            let mut all = [[9.0; 4]; 3];
            assert!(!channel.fill(0, &mut all) && !channel.fill(1, &mut all[..2]) && !channel.fill(u32::MAX, &mut all[..1]));
            assert_eq!(all, [[9.0; 4]; 3]);
            assert!(channel.fill(0, &mut all[..2]) && channel.fill(2, &mut []));
            assert_eq!(all, [[0.0; 4], [x, y, 0.0, 0.0], [9.0; 4]]);
        });
    }
}

#[test]
fn a_channel_that_cannot_be_is_refused() {
    let read = |vertices, channel| refused(&MadeMesh { vertices, channels: vec![channel], ..MadeMesh::default() });
    assert_eq!(read(1, [0, 0, 12, 1]), Refused::Unsupported("a mesh with vertices of format 12".into()));
    // A fifth number, a fifth stream, and any number of vertices that have none.
    for (vertices, channel) in [(1, [0, 0, 0, 5]), (0, [0, 0, 0, 8]), (1, [4, 0, 0, 1]), (u32::MAX, [0; 4]), (1, [0; 4])] {
        assert_eq!(read(vertices, channel), Refused::Malformed("m_VertexData"), "{channel:?}");
    }
}

#[test]
fn a_vertex_begins_at_a_multiple_of_four_bytes() {
    let made = MadeMesh { vertices: 2, channels: vec![[0, 0, 6, 3]], data: vec![1, 2, 3, 9, 4, 5, 6, 9], ..MadeMesh::default() };
    assert_eq!(mesh(&made, |mesh| mesh.expect("reads").vertices(&made.data).expect("are enough").position(1)), Some([4.0, 5.0, 6.0]));
    assert_eq!(mesh(&made, |mesh| mesh.expect("reads").vertices(&made.data[..7]).err()), Some(Refused::Malformed("m_VertexData")));
}

#[test]
fn a_section_draws_its_own_indices_from_its_base_vertex() {
    let sections = vec![[0, 3, 0, 0, 0, 3], [6, 2, 3, 100, 100, 2], [8, 2, 0, 0, 0, 1], [2, 2, 0, u32::MAX, 0, 2]];
    let drawn = |mesh: &Mesh, n: usize| mesh.indices(&mesh.sections[n]).map(|indices| indices.collect::<Vec<_>>());
    mesh(&MadeMesh { sections: sections.clone(), indices: words(&[0, 1, 2, 1, 0]), ..MadeMesh::default() }, |mesh| {
        let mesh = mesh.expect("reads");
        assert_eq!(mesh.sections.iter().map(|section| (section.topology, section.count)).collect::<Vec<_>>(), [(Topology::Triangles, 3), (Topology::Lines, 2), (Topology::Triangles, 2), (Topology::Triangles, 2)]);
        assert_eq!([0, 1, 2, 3].map(|n| drawn(&mesh, n)), [Ok(vec![0, 1, 2]), Ok(vec![101, 100]), Err(Refused::Malformed("m_IndexBuffer")), Ok(vec![0, 1])]);
    });
    let wide = MadeMesh { wide: true, sections: vec![[4, 1, 5, 1, 0, 0]], indices: [0u32, 70_000].map(u32::to_le_bytes).concat(), ..MadeMesh::default() };
    assert_eq!(mesh(&wide, |mesh| mesh.map(|mesh| drawn(&mesh, 0))), Ok(Ok(vec![70_001])));
    assert_eq!(refused(&MadeMesh { sections, wide: true, ..MadeMesh::default() }), Refused::Malformed("m_SubMeshes"));
}

#[test]
fn a_mesh_states_its_bones_and_where_its_vertices_lie() {
    let pose = std::array::from_fn(|n| n as f32);
    let made = MadeMesh { bind_poses: vec![pose], bones: vec![0xfeed], more: vec![1], stream: (64, 16, "archive:/CAB-1/CAB-1.resS"), ..MadeMesh::default() };
    mesh(&made, |mesh| {
        let mesh = mesh.expect("reads");
        assert_eq!((mesh.bone_hashes, mesh.more_influences), (vec![0xfeed], true));
        assert_eq!(mesh.bind_poses[0][1], [4.0, 5.0, 6.0, 7.0]);
        assert_eq!(mesh.data, Data::Streamed { path: "archive:/CAB-1/CAB-1.resS", range: 64..80 });
    });
    assert_eq!(refused(&MadeMesh { data: vec![0; 4], ..made }), Refused::Malformed("m_StreamData"));
}

#[test]
fn a_blend_shape_moves_vertices_in_frames() {
    let moved = |n: f32, vertex| ([n, 0.0, 0.0, 0.0, n, 0.0, 0.0, 0.0, n], vertex);
    let made = MadeMesh {
        moved: vec![moved(1.0, 4), moved(2.0, 5), moved(3.0, 4)],
        frames: vec![(0, 1, 50.0), (0, 0, 75.0), (1, 2, 100.0)],
        shapes: vec![("smile", 0, 2), ("wink", 2, 1)],
        ..MadeMesh::default()
    };
    mesh(&made, |mesh| {
        let shapes = mesh.expect("reads").shapes;
        assert_eq!(shapes.iter().map(|shape| (shape.name, shape.hash, shape.frames.len())).collect::<Vec<_>>(), [("smile", crc32fast::hash(b"smile"), 2), ("wink", crc32fast::hash(b"wink"), 1)]);
        assert!(shapes[0].frames[1].is_empty() && shapes[0].frames[0].normals && !shapes[0].frames[0].tangents);
        let wink = shapes[1].frames[0];
        assert_eq!((wink.weight, wink.len()), (100.0, 2));
        assert_eq!(wink.iter().map(|moved| (moved.vertex, moved.position[0], moved.normal[1], moved.tangent[2])).collect::<Vec<_>>(), [(5, 2.0, 2.0, 2.0), (4, 3.0, 3.0, 3.0)]);
    });
    // Neither a frame's vertices nor a shape's frames can be used twice.
    for frames in [vec![(0, 2, 1.0), (1, 1, 1.0)], vec![(0, 4, 1.0)]] {
        assert_eq!(refused(&MadeMesh { frames, ..made.clone() }), Refused::Malformed("m_Shapes"));
    }
    for shapes in [vec![("smile", 0, 2), ("wink", 1, 1)], vec![("smile", 0, 4)], vec![("wink", 2, 1)]] {
        assert_eq!(refused(&MadeMesh { shapes, ..made.clone() }), Refused::Malformed("m_Shapes"));
    }
}

#[test]
fn a_mesh_stored_in_another_way_is_refused_by_name() {
    let unsupported = |what: &'static str| Err(Refused::Unsupported(what.into()));
    let read = |[from, to]: [&str; 2]| with(43, &hat().bytes(), [from, to], |object| Mesh::read(object).map(|mesh| mesh.map(|mesh| mesh.vertex_count())));
    assert_eq!(read(["VertexData, version 3", "VertexData, version 2"]), unsupported("a mesh whose vertices are of version 2"));
    assert_eq!(read(["VertexData, version 3", "VertexData, version 4"]), unsupported("a mesh whose vertices are of version 4"));
    for (field, owner) in [("m_IndexFormat", "m_IndexFormat"), ("fullWeights", "m_Shapes"), ("m_NumItems", "m_CompressedMesh")] {
        assert_eq!(read([field, "m_Hat"]), Err(Refused::Malformed(owner)));
    }
    assert_eq!(read(["2b Mesh", "2b Hat"]), Ok(None));
    assert_eq!(refused(&MadeMesh { compressed: 3, ..hat() }), Refused::unsupported("a compressed mesh"));
}

#[test]
fn a_skinned_renderer_ties_a_mesh_to_its_materials_and_bones() {
    with(SkinnedRenderer::CLASSES[0], &skinned_renderer(43, &[4, 0, 5], 4), ["Mesh", "Mesh"], |object| {
        let renderer = SkinnedRenderer::read(object).expect("reads").expect("is a renderer");
        let ids = |all: &[Option<urtext_trees::Reference>]| all.iter().map(|to| to.map_or(0, |to| to.id)).collect::<Vec<_>>();
        assert_eq!(ids(&[renderer.object, renderer.mesh, renderer.root_bone]), [1, 43, 4]);
        assert_eq!((ids(&renderer.materials), ids(&renderer.bones)), (vec![0, 21], vec![4, 0, 5]));
        assert_eq!(Mesh::read(object).map(|mesh| mesh.is_none()), Ok(true));
    });
}

#[test]
fn a_transform_places_an_object_in_its_parent() {
    let read = |kind| with(Transform::CLASSES[0], &transform(104, 3, [1.0, 2.0, 3.0]), ["04 Transform", kind], Transform::read).expect("reads");
    let transform = read("04 Transform").expect("is a transform");
    assert_eq!((transform.object.map(|to| to.id), transform.parent.map(|to| to.id)), (Some(104), Some(3)));
    assert_eq!(transform.pose, Pose { rotation: [0.0, 0.0, 0.0, 1.0], translation: [1.0, 2.0, 3.0], scale: [1.0, 1.0, 2.0] });
    assert_eq!((read("04 RectTransform"), read("04 Hat")), (Some(transform), None));
}

#[test]
fn a_vector_has_the_numbers_of_its_kind_and_no_others() {
    // The same ten floats, but the first vector takes one of the second, or leaves it one, or has them in another order.
    let taken = ["    w: float\n  m_LocalPosition: Vector3f\n    x: float\n", "    w: float\n    v: float\n  m_LocalPosition: Vector3f\n"];
    let left = ["    w: float\n  m_LocalPosition: Vector3f\n", "  m_LocalPosition: Vector3f\n    w: float\n"];
    let other = ["m_LocalRotation: Quaternionf\n    x: float\n    y: float", "m_LocalRotation: Quaternionf\n    y: float\n    x: float"];
    for change in [taken, left, other] {
        let read = with(4, &transform(104, 3, [1.0, 2.0, 3.0]), change, |object| Transform::read(object).err());
        assert_eq!(read, Some(Refused::Malformed("m_LocalRotation")), "{change:?}");
    }
}

#[test]
fn an_object_of_a_scene_has_a_name() {
    let read = |kind| with(GameObject::CLASSES[0], &game_object("Hatter"), ["01 GameObject", kind], |object| GameObject::read(object).expect("reads").map(|object| object.name.to_string()));
    assert_eq!((read("01 GameObject").as_deref(), read("01 Hat")), (Some("Hatter"), None));
}

const POSE: Pose = Pose { rotation: [0.0, 0.0, 0.0, 1.0], translation: [0.0; 3], scale: [1.0; 3] };

fn skeleton(joints: &[(&str, Option<u32>)]) -> Skeleton {
    let mut skeleton = Skeleton::default();
    joints.iter().for_each(|&(name, parent)| _ = skeleton.add(name.into(), parent, POSE).expect("has its parent"));
    skeleton
}

#[test]
fn a_joint_is_added_after_its_parent() {
    let mut hatter = skeleton(&[("Hatter", None), ("Hips", Some(0))]);
    assert_eq!([Some(2), Some(7)].map(|parent| hatter.add("Hat".into(), parent, POSE)), [None, None]);
    assert_eq!((hatter.add("Hat".into(), Some(1), POSE), hatter.joints().len()), (Some(2), 3));
}

fn joints_of(joints: &[(&str, Option<u32>)], paths: &[&str]) -> Vec<Option<u32>> {
    skeleton(joints).joints_of(&paths.iter().map(|path| crc32fast::hash(path.as_bytes())).collect::<Vec<_>>())
}

#[test]
fn a_bone_is_found_by_its_path_wherever_the_model_lies() {
    let hatter = [("Hatter", None), ("Hips", Some(0)), ("Head", Some(1)), ("Hat", Some(2)), ("Shoe", Some(1))];
    let paths = ["Hips/Shoe", "", "Hips", "Hips/Head/Hat", "Glove"];
    let found = [Some(4), Some(0), Some(1), Some(3), None];
    assert_eq!(joints_of(&hatter, &paths), found);
    // Below other objects, some of which hold more, and after another root.
    let others = [("Tree", None), ("Leaf", Some(0)), ("Scene", None), ("Table", Some(2)), ("Cup", Some(3)), ("Party", Some(2))];
    let moved = |joint: Option<u32>| joint.map(|joint| joint + others.len() as u32);
    let scene: Vec<_> = others.into_iter().chain(hatter.map(|(name, parent)| (name, moved(parent).or(Some(5))))).collect();
    assert_eq!(joints_of(&scene, &paths), found.map(moved));
    // Below a long chain, each joint of which has more below it than the model has.
    let chain = (0..40).map(|n: u32| ("Shelf", n.checked_sub(1)));
    let deep: Vec<_> = chain.chain(hatter.map(|(name, parent)| (name, parent.map(|joint| joint + 40).or(Some(39))))).collect();
    assert_eq!(joints_of(&deep, &paths), found.map(|joint| joint.map(|joint| joint + 40)));
    // Held by a model that has more joints, and more below each of them.
    let held: Vec<_> = deep.iter().copied().chain([("Cane", Some(43)), ("Knob", Some(45)), ("Gem", Some(46))]).collect();
    assert_eq!(joints_of(&held, &["", "Knob", "Knob/Gem"]), [45, 46, 47].map(Some));
    assert_eq!(joints_of(&hatter, &["Glove", ""]), [None, None]);
    assert_eq!(joints_of(&[], &["Glove"]), [None]);
}

#[test]
fn of_two_joints_of_one_path_the_first_is_the_bone() {
    let twins = [("Hatter", None), ("Ear", Some(0)), ("Ear", Some(0)), ("Tip", Some(2))];
    assert_eq!(joints_of(&twins, &["Ear", "Ear/Tip", "Ear"]), [Some(1), Some(3), Some(1)]);
}

#[test]
fn of_two_roots_with_the_bones_the_one_with_more_below_it_is_the_model() {
    let hats = [("Rack", None), ("Hat", Some(0)), ("Hatter", None), ("Hat", Some(2)), ("Band", Some(3)), ("Feather", Some(4))];
    assert_eq!(joints_of(&hats, &["Hat"]), [Some(3)]);
    // The one with fewer below it holds more of the bones, and the last holds one that is not its own.
    let racks = [("Rack", None), ("Hat", Some(0)), ("Peg", Some(0)), ("Nail", Some(0)), ("Hatter", None), ("Hat", Some(4)), ("Shoe", Some(4)), ("Tree", None), ("Leaf", Some(7))];
    assert_eq!(joints_of(&racks, &["Hat", "Shoe", "Leaf"]), [Some(5), Some(6), None]);
}
