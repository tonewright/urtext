// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use read_at::ReadAt;
use urtext_unity_fixtures::{scene, transform, Archive, MadeMesh, Serialized, MODEL, Recorded};

use crate::assets::Data;
use crate::{FileId, Game, Indexer, Mesh, Opened, Reference, Refused, Skeleton, Rig, Trees, Wanted, Worker};

type Joints = [(i64, &'static str, i64)];
type Read = (Skeleton, Vec<Option<u32>>);

const HATTER: [(i64, &str, i64); 5] = [(2, "Hatter", 0), (3, "Hips", 2), (4, "Head", 3), (5, "Hat", 4), (6, "Shoe", 3)];

fn game<S: ReadAt>(files: Vec<(&str, S)>) -> Game<S> {
    let trees = Trees::default();
    trees.supply(MODEL).expect("are layouts");
    let (indexer, mut worker) = (Indexer::new(Wanted::new([4, 43])).with_trees(trees), Worker::default());
    let pages = files.into_iter().map(|(name, bytes)| (indexer.page(name, &bytes, &mut worker).expect("reads"), bytes)).map(|(page, bytes)| (bytes, page)).collect();
    indexer.game(pages).expect("fits")
}

fn first<S: ReadAt>(game: &Game<S>, worker: &mut Worker) -> Opened {
    let file: FileId = game.catalogue().asset(0).expect("holds an asset").file;
    game.open(file, worker).expect("opens")
}

fn bone(file: i32, id: i64) -> Option<Reference> {
    Some(Reference { file, id })
}

fn skeleton(files: Vec<(&str, Vec<u8>)>, bones: &[Option<Reference>]) -> Result<Read, Refused> {
    let (game, mut worker) = (game(files), Worker::default());
    let from = first(&game, &mut worker);
    game.skeleton(&from, bones, &mut worker).map(|Rig { skeleton, joints }| (skeleton, joints))
}

fn alone(joints: &Joints, bones: &[Option<Reference>]) -> Result<Read, Refused> {
    skeleton(vec![("level0", scene(joints).bytes())], bones)
}

fn names(skeleton: &Skeleton) -> Vec<(&str, Option<u32>, f32)> {
    skeleton.joints().iter().map(|joint| (&*joint.name, joint.parent, joint.pose.translation[0])).collect()
}

#[test]
fn a_skeleton_holds_each_bone_and_the_joints_above_it() {
    let (read, joints) = alone(&HATTER, &[bone(0, 5), None, bone(0, 6), bone(0, 4), bone(0, 77)]).expect("reads");
    assert_eq!(names(&read), [("Hatter", None, 2.0), ("Hips", Some(0), 3.0), ("Head", Some(1), 4.0), ("Hat", Some(2), 5.0), ("Shoe", Some(1), 6.0)]);
    assert_eq!(joints, [Some(3), None, Some(4), Some(2), None]);
}

#[test]
fn a_bone_of_another_file_is_read_with_the_joints_above_it_there() {
    let level = Serialized { externals: vec!["sharedassets0", "lost"], ..scene(&HATTER) }.bytes();
    // Both files number their joints alike.
    let shared = scene(&[(2, "Cane", 0), (3, "Knob", 2)]).bytes();
    let (read, joints) = skeleton(vec![("level0", level), ("sharedassets0", shared)], &[bone(1, 3), bone(0, 3), bone(2, 3), bone(1, 9)]).expect("reads");
    assert_eq!(names(&read), [("Cane", None, 2.0), ("Knob", Some(0), 3.0), ("Hatter", None, 2.0), ("Hips", Some(2), 3.0)]);
    assert_eq!(joints, [Some(1), Some(3), None, None]);
}

#[test]
fn many_bones_that_are_missing_cost_one_search() {
    // More archives than a worker keeps open.
    let copies = 20;
    let level = Serialized { externals: vec!["shared"], ..scene(&HATTER) }.bytes();
    let shared = Archive::of(vec![("shared", scene(&HATTER).bytes())]).bytes();
    let sources: Vec<_> = [("level0", &level)].into_iter().chain((0..copies).map(|_| ("shared.bundle", &shared))).map(|(name, bytes)| (name, Recorded::new(bytes))).collect();
    let game = game(sources.iter().map(|(name, source)| (*name, source)).collect());
    let reads = || sources.iter().map(|(_, source)| source.reads().len()).sum::<usize>();
    let from = first(&game, &mut Worker::default());
    let cost = |bones: usize| {
        let before = reads();
        let Rig { joints, .. } = game.skeleton(&from, &vec![bone(1, 77); bones], &mut Worker::default()).expect("reads");
        assert_eq!(joints, vec![None; bones]);
        reads() - before
    };
    assert!(cost(1) >= copies);
    assert_eq!(cost(1), cost(50));
}

#[test]
fn a_file_is_opened_only_if_no_other_of_its_name_holds_the_bone() {
    let level = Serialized { externals: vec!["shared"], ..scene(&HATTER) }.bytes();
    let (hatter, cane) = (scene(&HATTER).bytes(), scene(&[(20, "Cane", 0)]).bytes());
    // Those that were listed last are looked in first. More have the name than are ever tried.
    let names = ["shared"; 80];
    let files = [&hatter; 78].into_iter().chain([&cane, &hatter]);
    let sources: Vec<_> = [("level0", &level)].into_iter().chain(names.into_iter().zip(files)).map(|(name, bytes)| (name, Recorded::new(bytes))).collect();
    let game = game(sources.iter().map(|(name, source)| (*name, source)).collect());
    let mut worker = Worker::default();
    let from = first(&game, &mut worker);
    let indexed = sources.iter().map(|(_, source)| source.reads().len()).collect::<Vec<_>>();
    let touched = || sources.iter().zip(&indexed).skip(1).filter(|((_, source), before)| source.reads().len() > **before).count();
    let read = |bones: &[Option<Reference>], worker: &mut Worker| game.skeleton(&from, bones, worker).map(|rig| (rig.skeleton.joints().len(), rig.joints));
    assert_eq!(read(&[bone(1, 3), bone(1, 5)], &mut worker), Ok((4, vec![Some(1), Some(3)])));
    assert_eq!(touched(), 1);
    assert_eq!(read(&[bone(1, 3), bone(1, 20)], &mut worker), Ok((3, vec![Some(1), Some(2)])));
    assert_eq!(touched(), 2);
    assert_eq!(read(&[bone(1, 77)], &mut worker), Err(Refused::unsupported("a reference to one of more than 64 files of one name")));
}

#[test]
fn a_skeleton_opens_each_of_its_files_once_and_at_most_64() {
    let level = Serialized { externals: vec!["shared", "other"], ..scene(&HATTER) }.bytes();
    // As many files of each name, with a joint of its own in each.
    let with = |shared: i64, other: i64| {
        let of = |name, number, files| (1..=files).rev().map(move |n| ((name, scene(&[(n, "Link", 0)]).bytes()), bone(number, files + 1 - n)));
        let (files, bones): (Vec<_>, Vec<_>) = of("shared", 1, shared).chain(of("other", 2, other)).unzip();
        skeleton([("level0", level.clone())].into_iter().chain(files).collect(), &bones).map(|(read, _)| read.joints().len())
    };
    assert_eq!((with(64, 0), with(40, 24)), (Ok(64), Ok(64)));
    assert_eq!(with(65, 0), Err(Refused::unsupported("a reference to one of more than 64 files of one name")));
    assert_eq!(with(40, 25), Err(Refused::unsupported("a skeleton of more than 64 files")));
}

#[test]
fn a_skeleton_that_takes_too_much_decoding_is_refused() {
    // Every transform lies in one block, and every object that they place in the other.
    let joints: Vec<(i64, &str, i64)> = (1..=50).map(|n| (n, "Link", n - 1)).collect();
    let mut chain = scene(&joints);
    chain.objects.sort_by_key(|object| object.1);
    let bytes = chain.bytes();
    let half = bytes.len() / 2;
    let game = game(vec![("a.bundle", Archive { block: half + 1, ..Archive::of(vec![("CAB-1", bytes)]) }.bytes())]);
    let from = first(&game, &mut Worker::default());
    let read = |most| game.skeleton_within(most, &from, &[bone(0, 50)], &mut Worker::default()).map(|rig| rig.skeleton.joints().len());
    assert_eq!(read(4 * half as u64), Ok(50));
    assert_eq!(read(half as u64 / 2), Err(Refused::unsupported("a skeleton in packed blocks of more than 1 GB")));
}

#[test]
fn joints_that_cannot_be_are_refused() {
    assert_eq!(alone(&[(1, "Hen", 2), (2, "Egg", 1)], &[bone(0, 1)]), Err(Refused::Malformed("a bone's parent")));
    assert_eq!(alone(&[(1, "Hen", 9)], &[bone(0, 1)]).map(|_| ()).map_err(|why| matches!(why, Refused::Missing(_))), Err(true));
    assert_eq!(alone(&HATTER, &[bone(0, 103)]), Err(Refused::Malformed("a bone")));
    // Two transforms of one object, which would copy its name for each.
    let mut twice = scene(&HATTER);
    twice.objects[2].2 = transform(102, 2, [0.0; 3]);
    assert_eq!(skeleton(vec![("level0", twice.bytes())], &[bone(0, 3)]), Err(Refused::Malformed("a bone's object")));
    // An object and a parent in another file, whose reference begins with the file's number.
    for (at, what) in [(0, "a bone's object"), (52, "a bone's parent")] {
        let mut elsewhere = scene(&HATTER);
        elsewhere.objects[2].2[at] = 1;
        assert_eq!(skeleton(vec![("level0", elsewhere.bytes())], &[bone(0, 3)]), Err(Refused::Malformed(what)));
    }
}

#[test]
fn a_file_of_another_game_is_refused() {
    let [one, other] = [(); 2].map(|()| game(vec![("level0", scene(&HATTER).bytes())]));
    let mut worker = Worker::default();
    let from = first(&one, &mut worker);
    for id in [3, 77] {
        assert!(matches!(other.skeleton(&from, &[bone(0, id)], &mut worker), Err(Refused::Missing(_))), "{id}");
    }
}

#[test]
fn the_data_of_an_asset_is_read_from_the_file_it_lies_in() {
    let vertices = |x: f32| [x, 2.0, 3.0].map(f32::to_le_bytes).concat();
    let hat = MadeMesh { vertices: 1, channels: vec![[0, 0, 0, 3]], ..MadeMesh::default() };
    let held = MadeMesh { data: vertices(1.0), ..hat.clone() };
    let streamed = MadeMesh { stream: (4, 12, "archive:/CAB-1/CAB-1.resS"), ..hat };
    let mut file = scene(&[]);
    file.objects = [held, streamed].iter().zip(1..).map(|(mesh, id)| (id, 3, mesh.bytes())).collect();
    let stream = [vec![0; 4], vertices(9.0)].concat();
    let game = game(vec![("a.bundle", Archive::of(vec![("CAB-1", file.bytes()), ("CAB-1.resS", stream)]).bytes())]);
    let (mut worker, mut out) = (Worker::default(), Vec::new());
    let from = first(&game, &mut worker);
    for (id, x, elsewhere) in [(1, 1.0, false), (2, 9.0, true)] {
        let loaded = game.load(&from, id, &mut worker).expect("reads");
        let mesh = Mesh::read(&loaded.fields().expect("fits")).expect("reads").expect("is a mesh");
        let bytes = game.fetch(&from, &mesh.data, &mut worker, &mut out).expect("reads");
        assert_eq!(mesh.vertices(bytes).expect("are enough").position(0), Some([x, 2.0, 3.0]));
        assert_eq!(matches!(mesh.data, Data::Streamed { .. }), elsewhere);
    }
}
