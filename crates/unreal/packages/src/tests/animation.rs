// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use urtext_unreal_fixtures::{montage, skeleton_alone, Bulk, Played};
use super::DEPARTING;
use crate::{Additive, AnimMontage, AnimSequence, At, Clip, Departures, Header, Object, Package, Payloads, Place, Player, Pose, Reference, Refused, Skeleton};

fn read<T>((uasset, uexp): &(Vec<u8>, Vec<u8>), read: impl Fn(Object) -> Result<Option<T>, Refused>) -> Result<Option<T>, Refused> {
    Package::new(Header::read(uasset, &DEPARTING).expect("reads"), uexp).find(read)
}

const ELSEWHERE: Pose = Pose { rotation: [9.0; 4], translation: [9.0; 3], scale: [9.0; 3] };

// The poses of a clip, or the values of its curves, that ACL decodes. Each comes after its time.
fn decoded(clip: &str) -> Vec<Vec<f32>> {
    let at = clips::clips(clips::MADE).iter().position(|held| held.name == clip).expect("made");
    clips::poses(clips::MADE_POSES).nth(at).expect("as many poses as clips")
}

fn clip_of(name: &str) -> clips::Clip<'static> {
    clips::clips(clips::MADE).into_iter().find(|held| held.name == name).expect("made")
}

#[test]
fn a_sequence_plays_its_bones_and_curves_as_acl_does() {
    let curved = decoded("one float");
    for (moved, additive) in [("one segment", None), ("several segments", None), ("one sample", None), ("wraps", None), ("added to another", Some("AAT_LocalSpaceBase"))] {
        let (uasset, uexp) = Played { additive, ..Played::of(moved) }.package();
        let package = Package::new(Header::read(&uasset, &Departures::STOCK).expect("reads"), &uexp);
        let sequence = package.find(AnimSequence::read).expect("reads").expect("a sequence");
        let bytes = Payloads { uexp: &uexp, ubulk: None, uptnl: None }.at(sequence.place).expect("in range").expect("held");
        let (clip, mut player) = (sequence.clip(bytes).expect("opens"), Player::default());
        for want in decoded(moved) {
            // No track moves bone 0, and that of the last bone has no place here.
            let mut pose = vec![ELSEWHERE; sequence.bones.len()];
            player.pose(&clip, At::Seconds(want[0]), &mut pose);
            let made: Vec<f32> = pose[1..].iter().flat_map(|pose| [&pose.rotation[..], &pose.translation, &pose.scale].concat()).collect();
            assert_eq!((pose[0], &made[..]), (ELSEWHERE, &want[1..want.len() - 10]), "{moved} at {}", want[0]);
        }
        for want in &curved {
            assert_eq!(player.curves(&clip, At::Seconds(want[0])), &want[1..], "{moved} at {}", want[0]);
        }
    }
    let clip = Clip::open([&[], clip_of("one float").floats], ["ACL"; 2], &[], curved[0].len() - 1, false).expect("opens");
    let (rate, mut player) = (clip.sample_rate(), Player::default());
    let on_a_sample: Vec<_> = curved.iter().filter(|want| (0.0..=clip.duration()).contains(&want[0]) && (want[0] * rate).fract() == 0.0).collect();
    assert!(on_a_sample.len() > 1);
    for want in on_a_sample {
        assert_eq!(player.curves(&clip, At::Sample((want[0] * rate) as usize)), &want[1..], "sample at {}", want[0]);
    }
}

#[test]
fn a_loop_ends_with_its_first_sample_again() {
    let (uasset, uexp) = Played::of("wraps").package();
    let package = Package::new(Header::read(&uasset, &Departures::STOCK).expect("reads"), &uexp);
    let sequence = package.find(AnimSequence::read).expect("reads").expect("a sequence");
    let bytes = Payloads { uexp: &uexp, ubulk: None, uptnl: None }.at(sequence.place).expect("in range").expect("held");
    let (clip, mut player) = (sequence.clip(bytes).expect("opens"), Player::default());
    let mut pose = |at| {
        let mut pose = vec![ELSEWHERE; sequence.bones.len() + 1];
        player.pose(&clip, at, &mut pose);
        pose
    };
    let last = clip.samples() - 1;
    assert_eq!(clip.duration(), last as f32 / clip.sample_rate());
    assert_eq!(pose(At::Sample(last)), pose(At::Sample(0)));
    assert_eq!(pose(At::Seconds(clip.duration())), pose(At::Sample(0)));
    assert_ne!(pose(At::Sample(last - 1)), pose(At::Sample(0)));
}

#[test]
fn a_sequence_states_its_skeleton_bones_curves_and_events() {
    let made = Played { additive: Some("AAT_RotationOffsetMeshSpace"), ..Played::of("one segment") }.package();
    let told = read(&made, |object| {
        let Some(read) = AnimSequence::read(object)? else { return Ok(None) };
        assert!(matches!(&read.skeleton, Some(Reference::Imported { package, name, .. }) if (&package[..], &name[..]) == ("/Game/Hat/Hat_Skeleton", "Hat_Skeleton")));
        let events: Vec<_> = read.events.iter().map(|event| (event.name.to_string(), event.at, event.lasting, event.object.clone().map(Reference::into_owned))).collect();
        let curves: Vec<_> = read.curves.iter().map(|curve| curve.to_string()).collect();
        Ok(Some((read.length, read.rate, read.additive, read.bones.clone(), curves, events)))
    });
    let events = vec![("Chime".into(), 0.25, None, None), ("None".into(), 0.5, Some(0.25), Some(Reference::Exported(1)))];
    let (length, rate, additive, bones, curves, told) = told.expect("reads").expect("a sequence");
    assert_eq!((length, rate, additive, &curves[0][..], told), (2.0, 1.0, Some(Additive::MeshSpace), "Curve_0", events));
    assert_eq!(bones, (1..10).collect::<Vec<_>>());
}

#[test]
fn a_sequence_whose_bones_lie_apart_says_where() {
    let place = |apart| read(&Played { apart: Some(apart), ..Played::of("one segment") }.package(), |object| Ok(AnimSequence::read(object)?.map(|read| read.place)));
    assert_eq!(place(Bulk::Ubulk { at: 16, len: 40, fixed: false }), Ok(Some(Place::Ubulk(16, 40))));
}

#[test]
fn a_sequence_is_refused_with_the_reason() {
    let opened = |made: Played| {
        let made = made.package();
        read(&made, |object| {
            let Some(read) = AnimSequence::read(object)? else { return Ok(None) };
            let Place::Uexp(at, len) = read.place else { panic!("{:?}", read.place) };
            read.clip(&made.1[at as usize..][..len as usize]).map(|_| None::<()>)
        })
    };
    let of = || Played::of("one segment");
    assert_eq!(opened(of()), Ok(None));
    assert_eq!(opened(Played { version: 518, ..of() }), Err(Refused::Version(518)));
    assert_eq!(opened(Played { more: [1, 0], ..of() }), Err(Refused::Malformed("an animation's bones")));
    assert_eq!(opened(Played { more: [0, 1], ..of() }), Err(Refused::Malformed("an animation's curves")));
    // As many tracks as curves are named, but each of four numbers.
    assert_eq!(opened(Played { clips: ["one segment", "four floats"], ..of() }), Err(Refused::Malformed("an animation's curves")));
    assert_eq!(opened(Played { cooked: (0, true), ..of() }), Err(Refused::Unsupported("an animation that is not cooked".into())));
    assert_eq!(opened(Played { cooked: (1, false), ..of() }), Err(Refused::Unsupported("an animation that is not cooked".into())));
    assert_eq!(opened(Played { additive: Some("Upper"), ..of() }), Err(Refused::Malformed("an animation's properties")));
    assert_eq!(opened(Played::of("standing")), Err(Refused::Unsupported("an animation that leaves out what is as in its skeleton".into())));
}

#[test]
fn another_codecs_bytes_are_refused_by_its_name_however_few() {
    let opened = |codec, bytes: &[u8]| read(&Played { codecs: [codec, "ACL"], ..Played::of("one segment") }.package(), |object| {
        let Some(read) = AnimSequence::read(object)? else { return Ok(None) };
        read.clip(bytes).map(|_| None::<()>)
    });
    for bytes in [&[0; 12][..], &[0; 99]] {
        assert_eq!(opened("AnimCompress_PerTrackCompression_0", bytes), Err(Refused::Unsupported("an animation packed by AnimCompress_PerTrackCompression_0".into())));
    }
    assert_eq!(opened("AnimBoneCompressionCodec_ACL_0", &[0; 12]), Err(Refused::Short));
    assert_eq!(opened("AnimBoneCompressionCodec_ACL_0", &[0; 99]), Err(Refused::Malformed("an animation's packed movement")));
}

#[test]
fn a_montage_states_what_it_plays_and_when() {
    let nod = || Some(Reference::Imported { class: Some("AnimSequence".into()), package: "/Game/Hat/Hat_Skeleton".into(), name: "Nod".into() });
    for composite in [false, true] {
        let (uasset, uexp) = montage(composite, "EAnimLinkMethod::Proportional");
        let package = Package::new(Header::read(&uasset, &Departures::STOCK).expect("reads"), &uexp);
        let read = package.find(AnimMontage::read).expect("reads").expect("a montage");
        assert_eq!((read.length, read.rate, read.skeleton.is_none(), read.tracks.len()), (2.0, 1.5, true, 1));
        assert_eq!(read.tracks[0].slot.as_deref(), (!composite).then_some("Upper"));
        let segments: Vec<_> = read.tracks[0].segments.iter().map(|held| (held.animation == nod(), held.at, held.from, held.to, held.rate, held.times)).collect();
        assert_eq!(segments, [(true, 0.0, 0.5, 1.5, 1.0, 1), (true, 1.0, 0.0, 1.0, -2.0, 2)]);
        let sections: Vec<_> = read.sections.iter().map(|held| (&held.name[..], held.at, held.next.as_deref())).collect();
        assert_eq!(sections, if composite { vec![] } else { vec![("Start", 0.0, Some("End")), ("End", 1.0, None)] });
        assert_eq!(read.events.iter().map(|event| event.at).collect::<Vec<_>>(), [0.5, 0.75, 1.5]);
    }
    let sideways = read(&montage(false, "EAnimLinkMethod::Sideways"), |object| Ok(AnimMontage::read(object)?.map(|_| ())));
    assert_eq!(sideways, Err(Refused::Malformed("an animation's properties")));
}

#[test]
fn a_clip_of_more_samples_than_an_animation_has_is_refused_though_none_is_stored() {
    let mut bytes = clip_of("one segment").transforms.to_vec();
    // No tracks, and as many samples as the header can state.
    bytes[16..20].fill(0);
    bytes[20..24].fill(0xFF);
    let opened = Clip::open([&bytes, &[]], ["ACL"; 2], &[], 0, false).map(|_| ());
    assert_eq!(opened, Err(Refused::Malformed("an animation's samples")));
}

#[test]
fn a_skeleton_reads_as_that_of_a_mesh() {
    let bones = read(&skeleton_alone(), Skeleton::read).expect("reads").expect("a skeleton").bones;
    assert_eq!(bones.iter().map(|bone| (&bone.name[..], bone.parent)).collect::<Vec<_>>(), [("Root", None), ("Head", Some(0)), ("Tip", Some(1))]);
    assert_eq!((bones[0].pose.scale, bones[2].pose.translation), ([2.0; 3], [10.0, 0.0, 0.0]));
}
