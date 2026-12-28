// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use urtext_cursor::Refused;
use urtext_trees::Reference;
use urtext_unity_fixtures::{MadeClip, MadeCurve};

use super::with;
use crate::{AnimationClip, At, Clip, Data, EulerOrder, Event, Moves, Player, Pose, Property, Skeleton};

const NOTHING: [&str; 2] = ["AnimationClip", "AnimationClip"];
const STILL: Pose = Pose { rotation: [0.0, 0.0, 0.0, 1.0], translation: [0.0; 3], scale: [1.0; 3] };

fn read<R>(made: &MadeClip, read: impl FnOnce(Result<AnimationClip, Refused>) -> R) -> R {
    with(AnimationClip::CLASSES[0], &made.bytes(), NOTHING, |object| read(AnimationClip::read(object).map(|clip| clip.expect("is a clip"))))
}

// Opens a clip and plays it, with all its samples in it or in `apart`.
fn played<R>(made: &MadeClip, apart: &[u8], play: impl FnOnce(&AnimationClip, &Clip) -> R) -> R {
    read(made, |clip| {
        let clip = clip.expect("reads");
        let opened = clip.clip(apart).expect("opens");
        play(&clip, &opened)
    })
}

fn refused(made: &MadeClip) -> Refused {
    read(made, |clip| clip.and_then(|clip| clip.clip(&[]).map(|_| ()))).expect_err("is refused")
}

fn path(name: &str) -> u32 {
    crc32fast::hash(name.as_bytes())
}

fn transforms(count: u32) -> impl Iterator<Item = [u32; 5]> {
    (0..count).flat_map(|bone| [2, 1, 3].map(|property| [bone + 1, property, 4, 0, 0]))
}

// The clip `name` of those that ACL made, and what ACL decodes from its transforms or its floats: a time, then all numbers.
fn acl(name: &str) -> (clips::Clip<'static>, Vec<Vec<f32>>) {
    let at = clips::clips(clips::MADE).iter().position(|clip| clip.name == name).expect("made");
    (clips::clips(clips::MADE).swap_remove(at), clips::poses(clips::MADE_POSES).nth(at).expect("as many as clips"))
}

fn joined(first: &[u8], second: &[u8]) -> Vec<u8> {
    let mut all = first.to_vec();
    all.resize(all.len().next_multiple_of(16), 0);
    [all, second.to_vec()].concat()
}

// A streamed curve that rises from 1 by 2 a second and stays at 3 from half a second on, and one that is 5.
fn streamed() -> MadeClip {
    let frames = vec![(f32::MIN, vec![(0, [0.0, 0.0, 0.0, 1.0]), (1, [0.0, 0.0, 0.0, 5.0])]), (0.0, vec![(0, [0.0, 0.0, 2.0, 1.0])]), (0.5, vec![(0, [0.0, 0.0, 0.0, 3.0])]), (f32::INFINITY, vec![])];
    MadeClip { bindings: vec![[0, 7, 23, 22, 0], [0, 8, 23, 22, 0]], streamed: (frames, 2), ..MadeClip::default() }
}

#[test]
fn a_clip_has_the_numbers_of_acl_then_the_streamed_the_dense_and_the_constant_ones() {
    let ((bones, moved), (curves, valued)) = (acl("one segment"), acl("one float"));
    let (tracks, floats) = ((moved[0].len() as u32 - 1) / 10, valued[0].len() as u32 - 1);
    let mut made = MadeClip { acl: (joined(bones.transforms, curves.floats), vec![], tracks * 10 + floats), dense: (vec![0.0, 10.0, 2.0, 20.0], 2), constant: vec![4.0], ..streamed() };
    made.bindings = transforms(tracks).chain((0..floats + 5).map(|n| [0, n, 23, 22, 0])).collect();
    // Not all times of the poses are those of the floats.
    let end = moved.iter().chain(&valued).map(|pose| pose[0]).fold(0.0, f32::max);
    made.span.1 = end;
    played(&made, &[], |clip, opened| {
        let (mut player, width) = (Player::default(), clip.tracks.iter().map(|track| track.width()).sum::<usize>());
        for want in moved.iter().filter(|want| want[0] >= 0.0) {
            let values = player.values(opened, At::Seconds(want[0])).to_vec();
            assert_eq!((values.len(), &values[..want.len() - 1]), (width, &want[1..]), "at {}", want[0]);
        }
        for want in valued.iter().filter(|want| want[0] >= 0.0) {
            assert_eq!(player.values(opened, At::Seconds(want[0]))[moved[0].len() - 1..][..want.len() - 1], want[1..], "at {}", want[0]);
        }
        let mut last = |time| player.values(opened, At::Seconds(time))[width - 5..].to_vec();
        assert_eq!([last(0.0), last(0.25), last(0.3125)], [vec![1.0, 5.0, 0.0, 10.0, 4.0], vec![1.5, 5.0, 0.0, 10.0, 4.0], vec![1.625, 5.0, 1.0, 15.0, 4.0]]);
    });
}

#[test]
fn a_clip_plays_backwards_and_after_another_as_it_plays_alone() {
    let other = MadeClip { constant: vec![9.0], bindings: vec![[0, 7, 23, 22, 0]], ..MadeClip::default() };
    played(&streamed(), &[], |clip, opened| played(&other, &[], |_, other| {
        let mut player = Player::default();
        let mut first = |clip: &Clip, at| player.values(clip, at)[0];
        assert_eq!(clip.samples(), 9);
        let samples = [2, 8, 1, 0, 99].map(|n| first(opened, At::Sample(n)));
        assert_eq!(samples, [1.5, 3.0, 1.25, 1.0, 3.0]);
        assert_eq!([first(other, At::Seconds(0.75)), first(opened, At::Seconds(0.25))], [9.0, 1.5]);
        assert_eq!([-1.0, f32::NAN, f32::INFINITY].map(|time| first(opened, At::Seconds(time))), [1.0, 1.0, 3.0]);
    }));
}

#[test]
fn a_sample_is_one_moment_of_every_part() {
    let (bones, _) = acl("one segment");
    let tracks = 9;
    let made = |start| MadeClip { acl: (bones.transforms.to_vec(), vec![], tracks * 10), bindings: transforms(tracks).chain(streamed().bindings).collect(), span: (start, 1.0), ..streamed() };
    for (start, sample, time) in [(0.0, 1, 1.0 / MadeClip::RATE), (0.375, 0, 0.375), (0.0, 99, 1.0)] {
        played(&made(start), &[], |_, opened| {
            let mut player = Player::default();
            assert_eq!(player.values(opened, At::Sample(sample)).to_vec(), player.values(opened, At::Seconds(time)), "sample {sample} from {start}");
        });
    }
}

#[test]
fn samples_that_lie_apart_are_given_to_open_a_clip() {
    let clip = clips::clips(clips::MADE).into_iter().find(|clip| !clip.database.is_empty() && !clip.bulk.is_empty()).expect("made");
    let (_, moved) = acl(clip.name);
    let tracks = (moved[0].len() as u32 - 1) / 10;
    let made = MadeClip { acl: (clip.transforms.to_vec(), clip.database.to_vec(), tracks * 10), bindings: transforms(tracks).collect(), span: (0.0, 100.0), stream: (16, clip.bulk.len() as u32, "CAB-1.resS"), ..MadeClip::default() };
    played(&made, clip.bulk, |read, opened| {
        assert_eq!(read.data, Data::Streamed { path: "CAB-1.resS", range: 16..16 + clip.bulk.len() as u64 });
        let mut player = Player::default();
        for want in moved.iter().filter(|want| want[0] >= 0.0) {
            assert_eq!(player.values(opened, At::Seconds(want[0])), &want[1..], "at {}", want[0]);
        }
    });
}

#[test]
fn a_pose_moves_the_joints_that_the_paths_of_the_tracks_name() {
    let (bones, moved) = acl("one segment");
    let tracks = (moved[0].len() as u32 - 1) / 10;
    let mut made = MadeClip { acl: (bones.transforms.to_vec(), vec![], tracks * 10), constant: vec![0.0, 0.0, 3.0, 4.0, 90.0, 0.0, 0.0, 7.0, 8.0, 9.0, 0.5], ..MadeClip::default() };
    made.bindings = transforms(tracks).chain([[path("Hat"), 2, 4, 0, 0], [path("Hat/Pin"), 4, 4, 4, 0], [path("Hat/Pin"), 1, 4, 0, 0], [path("Hat"), 20, 137, 20, 0]]).collect();
    made.bindings[..3].iter_mut().for_each(|binding| binding[0] = 0);
    let mut skeleton = Skeleton::default();
    let mut above = None;
    for name in ["Root", "Hat", "Pin"] {
        above = skeleton.add(name.into(), above, STILL);
    }
    played(&made, &[], |clip, opened| {
        let joints = skeleton.joints_of(&clip.tracks.iter().map(|track| track.path).collect::<Vec<_>>());
        let mut pose = vec![STILL; 3];
        Player::default().pose(opened, At::Sample(0), &joints, &mut pose);
        let first = moved.iter().find(|want| want[0] == 0.0).expect("the first sample");
        assert_eq!([&pose[0].rotation[..], &pose[0].translation, &pose[0].scale].concat(), first[1..11]);
        let turned = Pose { rotation: [0.0, 0.0, 0.6, 0.8], ..STILL };
        let half = std::f32::consts::FRAC_1_SQRT_2;
        assert_eq!(pose[1], turned);
        assert_eq!((pose[2].translation, pose[2].scale), ([7.0, 8.0, 9.0], [1.0; 3]));
        assert!(pose[2].rotation.iter().zip([half, 0.0, 0.0, half]).all(|(a, b)| (a - b).abs() < 1e-6), "{:?}", pose[2]);
    });
}

#[test]
fn angles_are_applied_in_their_order() {
    let angles = [30.0f32, 50.0, 70.0];
    let turn = |[x, y, z]: [f32; 3], axis: usize| {
        let (sin, cos) = angles[axis].to_radians().sin_cos();
        [[x, y * cos - z * sin, y * sin + z * cos], [x * cos + z * sin, y, z * cos - x * sin], [x * cos - y * sin, x * sin + y * cos, z]][axis]
    };
    let cross = |[ax, ay, az]: [f32; 3], [bx, by, bz]: [f32; 3]| [ay * bz - az * by, az * bx - ax * bz, ax * by - ay * bx];
    use EulerOrder::*;
    for (order, axes) in [(Xyz, [0, 1, 2]), (Xzy, [0, 2, 1]), (Yzx, [1, 2, 0]), (Yxz, [1, 0, 2]), (Zxy, [2, 0, 1]), (Zyx, [2, 1, 0])] {
        let (from, [x, y, z, w]) = ([1.0, 2.0, 3.0], order.quaternion(angles));
        let (want, twice) = (axes.into_iter().fold(from, turn), cross([x, y, z], from).map(|n| 2.0 * n));
        let more = cross([x, y, z], twice);
        assert!((0..3).all(|n| (from[n] + w * twice[n] + more[n] - want[n]).abs() < 1e-5), "{order:?}");
    }
}

fn curve(keys: Vec<(f32, Vec<f32>, u32, Vec<f32>)>) -> MadeCurve {
    MadeCurve { path: "Hat/Pin", property: ("m_Alpha", 225), keys, modes: [2, 2, 4] }
}

#[test]
fn a_legacy_curve_goes_from_key_to_key_by_their_slopes_and_weights() {
    let steep = f32::INFINITY;
    let weights = || vec![0.0; 2];
    let curves = [
        // A straight line, a step, one that starts and ends level, and that one with weights.
        vec![(0.0, vec![0.0, 0.0, 4.0], 0, weights()), (1.0, vec![4.0, 4.0, 0.0], 0, weights())],
        vec![(0.0, vec![1.0, 0.0, steep], 0, weights()), (1.0, vec![4.0, 4.0, 0.0], 0, weights())],
        vec![(0.0, vec![0.0, 0.0, 0.0], 0, weights()), (1.0, vec![1.0, 0.0, 0.0], 0, weights())],
        vec![(0.0, vec![0.0, 0.0, 0.0], 2, vec![0.0, 1.0]), (1.0, vec![1.0, 0.0, 0.0], 1, vec![0.0, 0.0])],
    ];
    let made = MadeClip { legacy: true, curves: curves.map(|keys| (5, curve(keys))).to_vec(), ..MadeClip::default() };
    played(&made, &[], |clip, opened| {
        assert_eq!((clip.start, clip.stop, clip.samples()), (0.0, 1.0, 9));
        let mut player = Player::default();
        assert_eq!(player.values(opened, At::Seconds(0.25))[..3], [1.0, 1.0, 0.15625]);
        // Halfway along the last, seven eighths of its time are over.
        let late = player.values(opened, At::Seconds(0.875))[3];
        assert!((late - 0.5).abs() < 1e-6, "{late}");
        assert_eq!(player.values(opened, At::Seconds(1.0)), [4.0, 4.0, 1.0, 1.0]);
    });
}

#[test]
fn a_legacy_clip_names_what_it_moves() {
    let key = |numbers: usize| (0.5, vec![0.25; 3 * numbers], 0, vec![0.0; 2 * numbers]);
    let shape = MadeCurve { property: ("blendShape.Smile", 137), ..curve(vec![key(1)]) };
    let mut curves = vec![(0, curve(vec![key(4)])), (2, curve(vec![key(3)])), (3, curve(vec![key(3)])), (4, curve(vec![key(3)])), (5, curve(vec![key(1)])), (5, shape), (5, curve(vec![]))];
    curves[1].1.modes[2] = 0;
    let made = MadeClip { legacy: true, wrap: 2, curves, pictures: vec![(0.0, 7), (0.75, 0)], events: vec![(0.5, "Chime")], ..MadeClip::default() };
    played(&made, &[], |clip, opened| {
        let named = |name, class, object| Moves::Property(Property { class, script: None, name: Some(name), id: path(name), kind: 0, object });
        let moves = [Moves::Rotation, Moves::Euler(EulerOrder::Xyz), Moves::Translation, Moves::Scale, named("m_Alpha", 225, false), Moves::Shape(path("Smile")), named("m_Sprite", 212, true)];
        assert_eq!(clip.tracks.iter().map(|track| track.moves).collect::<Vec<_>>(), moves);
        assert!(clip.tracks.iter().all(|track| (track.path, track.path_name) == (path("Hat/Pin"), Some("Hat/Pin"))));
        assert_eq!((clip.name, clip.repeats, clip.stop, &clip.objects[..]), ("Nod", true, 0.75, &[Some(Reference { file: 0, id: 7 }), None][..]));
        assert_eq!(clip.events, [Event { at: 0.5, function: "Chime", text: "felt", object: Some(Reference { file: 0, id: 9 }), float: 0.5, integer: -3 }]);
        let mut player = Player::default();
        assert_eq!([0.5, 0.75].map(|time| player.values(opened, At::Seconds(time)).last().copied()), [Some(0.0), Some(1.0)]);
    });
}

#[test]
fn a_curve_repeats_only_where_it_says_so() {
    let line = || curve(vec![(0.25, vec![0.0, 0.0, 4.0], 0, vec![0.0; 2]), (0.5, vec![1.0, 4.0, 0.0], 0, vec![0.0; 2])]);
    let made = |modes| MadeClip { legacy: true, curves: vec![(5, MadeCurve { modes, ..line() }), (5, curve(vec![(1.0, vec![0.0; 3], 0, vec![0.0; 2])]))], ..MadeClip::default() };
    let first = |modes, times: [f32; 4]| played(&made(modes), &[], |_, opened| times.map(|time| Player::default().values(opened, At::Seconds(time))[0]));
    assert_eq!(first([2, 2, 4], [0.0, 0.25, 0.5, 0.625]), [0.0, 0.0, 1.0, 1.0]);
    assert_eq!(first([1, 1, 4], [0.125, 0.25, 0.5, 0.625]), [0.5, 0.0, 1.0, 0.5]);
    assert_eq!(refused(&made([0, 2, 4])), Refused::unsupported("an animation curve that goes back and forth"));
}

#[test]
fn an_additive_clip_has_what_it_was_made_against() {
    let made = |reference| MadeClip { reference, loops: true, ..streamed() };
    read(&made(vec![1.0, 2.0]), |clip| assert_eq!(clip.map(|clip| (clip.reference, clip.repeats)), Ok((vec![1.0, 2.0], true))));
    assert_eq!(refused(&made(vec![1.0])), Refused::Malformed("m_ValueArrayReferencePose"));
}

#[test]
fn a_clip_of_the_engine_itself_reads_without_what_a_game_added() {
    let made = MadeClip { stock: true, ..streamed() };
    let trees = urtext_trees::Trees::default();
    let kind = trees.supply(&urtext_unity_fixtures::clip_layout(true)).expect("is a layout")[0].kind;
    let (tree, bytes) = (trees.get(&kind).expect("is supplied"), made.bytes());
    let clip = AnimationClip::read(&tree.object(&bytes).expect("fits")).expect("reads").expect("is a clip");
    assert_eq!((Player::default().values(&clip.clip(&[]).expect("opens"), At::Seconds(0.25)), clip.data.clone()), (&[1.5, 5.0][..], Data::Held(&[])));
}

#[test]
fn what_later_engines_say_of_a_curve_is_read_and_whole_numbers_are_refused() {
    let read = |made: &MadeClip, from: &str, to: &str| with(74, &made.bytes(), [from, to], |object| AnimationClip::read(object).map(|clip| clip.expect("is a clip").tracks.len()));
    let (last, whole) = ("isPPtrCurve: UInt8, aligned", Err(Refused::unsupported("an animation curve of whole numbers")));
    assert_eq!(read(&streamed(), last, "isPPtrCurve: UInt8\n          isIntCurve: UInt8\n          isSerializeReferenceCurve: UInt8, aligned"), Ok(2));
    let int = MadeClip { bindings: vec![[0, 7, 23, 22, 1]; 2], ..streamed() };
    assert_eq!(read(&int, last, "isIntCurve: UInt8\n          isPPtrCurve: UInt8, aligned"), whole);
    let (count, counts) = ("curveCount: unsigned int", "curveCount: UInt16\n          discreteCurveCount: UInt16");
    assert_eq!(read(&streamed(), count, counts), Ok(2));
    let discrete = MadeClip { streamed: (streamed().streamed.0, 2 | 1 << 16), ..streamed() };
    assert_eq!(read(&discrete, count, counts), whole);
}

#[test]
fn a_clip_whose_parts_do_not_agree_is_refused() {
    let frame = |time, curve| (time, vec![(curve, [0.0; 4])]);
    let with = |frames, change: fn(&mut MadeClip)| {
        let mut made = MadeClip { streamed: (frames, 2), ..streamed() };
        change(&mut made);
        refused(&made)
    };
    let good = || vec![frame(0.0, 0)];
    assert_eq!(with(vec![frame(0.0, 2)], |_| {}), Refused::Malformed("m_StreamedClip"));
    assert_eq!(with(vec![frame(1.0, 0), frame(0.5, 0)], |_| {}), Refused::Malformed("m_StreamedClip"));
    for time in [f32::NAN, f32::NEG_INFINITY] {
        assert_eq!(with(vec![frame(time, 0)], |_| {}), Refused::Malformed("m_StreamedClip"));
    }
    assert_eq!(with(good(), |made| made.constant = vec![1.0]), Refused::Malformed("m_ClipBindingConstant"));
    assert_eq!(with(good(), |made| made.bindings[0] = [0, 5, 4, 0, 0]), Refused::Malformed("genericBindings"));
    assert_eq!(with(good(), |made| made.bindings[0] = [0, 4, 4, 6, 0]), Refused::Malformed("the order of rotations"));
    assert_eq!(with(good(), |made| made.dense = (vec![1.0], 2)), Refused::Malformed("m_DenseClip"));
    let long = urtext_motion::MOST_SAMPLES + 1;
    assert_eq!(refused(&MadeClip { dense: (vec![0.0; long], 1), bindings: vec![[0, 7, 23, 22, 0]; 3], ..streamed() }), Refused::Malformed("m_DenseClip"));
    assert_eq!(with(good(), |made| (made.acl.2, made.bindings[1]) = (2, [0, 1, 4, 0, 0])), Refused::Malformed("m_aclClip"));
    for span in [(1.0, 0.0), (0.0, f32::NAN), (0.0, 1e9)] {
        assert_eq!(refused(&MadeClip { span, ..streamed() }), Refused::Malformed("an animation's samples"));
    }
    let standing = acl("standing");
    let tracks = (standing.1[0].len() as u32 - 1) / 10;
    let standing = MadeClip { acl: (standing.0.transforms.to_vec(), vec![], tracks * 10), bindings: transforms(tracks).collect(), ..MadeClip::default() };
    assert_eq!(refused(&standing), Refused::unsupported("an animation that leaves out what is as in its skeleton"));
    let legacy = |list, keys| refused(&MadeClip { legacy: true, curves: vec![(list, curve(keys))], ..MadeClip::default() });
    let key = |time| (time, vec![0.0; 3], 0, vec![0.0; 2]);
    assert_eq!(legacy(5, vec![key(1.0), key(0.5)]), Refused::Malformed("an animation's keys"));
    assert_eq!(legacy(1, vec![]), Refused::unsupported("an animation of compressed rotations"));
}
