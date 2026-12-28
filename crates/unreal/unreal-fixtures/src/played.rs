// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::mesh::skeleton;
use crate::{bulk, package_of, Bulk, Export, Import, Tagged, W};

const NAMES: [&str; 45] = [
    "None", "/Game/Hat/Hat_Skeleton", "Hat_Skeleton", "Skeleton", "AnimSequence", "AnimMontage", "AnimComposite", "Hat_Nod", "Nod", "Chime", "Root", "Head", "Tip", "Curve", "Upper",
    "Start", "End", "FloatProperty", "ObjectProperty", "NameProperty", "IntProperty", "ByteProperty", "StructProperty", "ArrayProperty", "AdditiveAnimType", "EAdditiveAnimationType", "SequenceLength",
    "RateScale", "Notifies", "AnimNotifyEvent", "NotifyName", "Notify", "NotifyStateClass", "Duration", "LinkValue", "SegmentBeginTime", "SegmentLength", "LinkMethod", "EAnimLinkMethod", "SlotAnimTracks",
    "SlotAnimationTrack", "SlotName", "AnimTrack", "AnimSegments", "AnimSegment",
];
const MORE: [&str; 17] = [
    "AnimReference", "StartPos", "AnimStartTime", "AnimEndTime", "AnimPlayRate", "LoopingCount", "CompositeSections", "CompositeSection", "SectionName", "NextSectionName", "AnimationTrack",
    "EAnimLinkMethod::Relative", "EAnimLinkMethod::Proportional", "AAT_LocalSpaceBase", "AAT_RotationOffsetMeshSpace", "EAnimLinkMethod::Sideways", "BoolProperty",
];
const IMPORTS: [Import; 7] = [
    Import { class: "None", outer: 0, name: "/Game/Hat/Hat_Skeleton" },
    Import { class: "Skeleton", outer: -1, name: "Hat_Skeleton" },
    Import { class: "None", outer: 0, name: "AnimSequence" },
    Import { class: "None", outer: 0, name: "AnimMontage" },
    Import { class: "None", outer: 0, name: "Skeleton" },
    Import { class: "AnimSequence", outer: -1, name: "Nod" },
    Import { class: "None", outer: 0, name: "AnimComposite" },
];
const SKELETON: i32 = -2;
const NOD: i32 = -6;

/// The animation sequence `Hat_Nod` of the skeleton `/Game/Hat/Hat_Skeleton`, whose movement is made of clips that ACL
/// packed.
pub struct Played {
    /// The names of two clips among [`clips::MADE`], one for the bones and one for the curves.
    pub clips: [&'static str; 2],
    /// The names of the codecs of the bones and of the curves.
    pub codecs: [&'static str; 2],
    /// Its `AdditiveAnimType`, if it states one.
    pub additive: Option<&'static str>,
    /// How many more bones than the clip's tracks, and more curves, it names.
    pub more: [usize; 2],
    /// Where the bytes of the bones lie, if they are stored as bulk data.
    pub apart: Option<Bulk>,
    /// The first byte of its strip flags, and whether its movement follows.
    pub cooked: (u8, bool),
    /// The engine's file version.
    pub version: i32,
}

impl Played {
    /// Returns a sequence as the engine cooks it, with the bones of the clip `bones`.
    pub fn of(bones: &'static str) -> Played {
        Played { clips: [bones, "one float"], codecs: ["AnimBoneCompressionCodec_ACL_0", "Curves.Curves:AnimCurveCompressionCodec_ACL_0"], additive: None, more: [0; 2], apart: None, cooked: (1, true), version: 522 }
    }

    /// Returns the `.uasset` and the `.uexp`. The sequence has two events: `Chime` at 0.25 seconds, and its second
    /// export from 0.5 for a quarter of a second. Track `n` of the clip moves bone `n + 1`, and the curves are `Curve_0`
    /// and on.
    pub fn package(&self) -> (Vec<u8>, Vec<u8>) {
        let clips = clips::clips(clips::MADE);
        let [moved, curved] = self.clips.map(|name| clips.iter().find(|clip| clip.name == name).expect("a clip of this name"));
        let tracks = |bytes: &[u8]| bytes.get(16..20).map_or(0, |count| u32::from_le_bytes(count.try_into().expect("four bytes")) as usize);
        let names = names();
        let (tags, mut w) = (Tagged(&names), W::default());
        object(&tags, &mut w, "Skeleton", SKELETON);
        float(&tags, &mut w, "SequenceLength", 2.0);
        if let Some(additive) = self.additive {
            chosen(&tags, &mut w, "AdditiveAnimType", "EAdditiveAnimationType", additive);
        }
        let mut events = W::default();
        name(&tags, &mut events, "NotifyName", "Chime");
        float(&tags, &mut events, "LinkValue", 0.25);
        tags.name(&mut events, "None");
        object(&tags, &mut events, "NotifyStateClass", 2);
        float(&tags, &mut events, "Duration", 0.25);
        float(&tags, &mut events, "LinkValue", 0.5);
        tags.name(&mut events, "None");
        tags.structures(&mut w, "Notifies", "AnimNotifyEvent", 2, &events.0);
        tags.name(&mut w, "None");
        w.i32(0);
        // The skeleton's GUID.
        w.zeros(16).u8(self.cooked.0).u8(0).i32(self.cooked.1.into()).i32(1_000);
        let (bones, curves) = (tracks(moved.transforms) + self.more[0], tracks(curved.floats) + self.more[1]);
        w.i32(bones as i32);
        (0..bones).for_each(|bone| _ = w.i32(bone as i32 + 1));
        w.i32(curves as i32);
        (0..curves).for_each(|curve| tags.name(&mut w, &format!("Curve_{curve}")));
        w.i32(moved.transforms.len() as i32).i32(self.apart.is_some().into());
        match &self.apart {
            Some(apart) => _ = bulk(&mut w, apart),
            None => w.0.extend(moved.transforms),
        }
        w.fstring(self.codecs[0]).fstring(self.codecs[1]).i32(curved.floats.len() as i32).0.extend(curved.floats);
        w.i32(0).i32(0);
        exported(-3, w.0, self.version)
    }
}

/// Returns the `.uasset` and the `.uexp` of a montage, or of a composite, which has no slot and no sections. It plays
/// `Nod` from 0.5 to 1.5 seconds in the slot `Upper`, and from 1 second on again, backwards and twice, at twice the
/// speed. Its sections are `Start`, which goes on with `End`, and `End` at 1 second. It has three events: at 0.5 seconds,
/// 0.25 after that, and halfway through the second segment, linked by the engine's method `last`.
pub fn montage(composite: bool, last: &str) -> (Vec<u8>, Vec<u8>) {
    let names = names();
    let tags = Tagged(&names);
    let mut segments = W::default();
    object(&tags, &mut segments, "AnimReference", NOD);
    float(&tags, &mut segments, "AnimStartTime", 0.5);
    float(&tags, &mut segments, "AnimEndTime", 1.5);
    tags.name(&mut segments, "None");
    object(&tags, &mut segments, "AnimReference", NOD);
    [("StartPos", 1.0), ("AnimEndTime", 1.0), ("AnimPlayRate", -2.0)].iter().for_each(|(name, value)| float(&tags, &mut segments, name, *value));
    tags.head(&mut segments, "LoopingCount", "IntProperty", 4, None);
    segments.i32(2);
    tags.name(&mut segments, "None");
    let (mut track, mut w) = (W::default(), W::default());
    tags.structures(&mut track, "AnimSegments", "AnimSegment", 2, &segments.0);
    tags.name(&mut track, "None");
    float(&tags, &mut w, "SequenceLength", 2.0);
    float(&tags, &mut w, "RateScale", 1.5);
    if composite {
        tags.structure(&mut w, "AnimationTrack", "AnimTrack", &track.0);
    } else {
        let mut slot = W::default();
        name(&tags, &mut slot, "SlotName", "Upper");
        tags.structure(&mut slot, "AnimTrack", "AnimTrack", &track.0);
        tags.name(&mut slot, "None");
        tags.structures(&mut w, "SlotAnimTracks", "SlotAnimationTrack", 1, &slot.0);
        let mut sections = W::default();
        name(&tags, &mut sections, "SectionName", "Start");
        name(&tags, &mut sections, "NextSectionName", "End");
        tags.name(&mut sections, "None");
        name(&tags, &mut sections, "SectionName", "End");
        float(&tags, &mut sections, "LinkValue", 1.0);
        tags.name(&mut sections, "None");
        tags.structures(&mut w, "CompositeSections", "CompositeSection", 2, &sections.0);
    }
    let mut events = W::default();
    for (method, value) in [(None, 0.5), (Some("EAnimLinkMethod::Relative"), 0.25), (Some(last), 0.5)] {
        if let Some(method) = method {
            chosen(&tags, &mut events, "LinkMethod", "EAnimLinkMethod", method);
        }
        [("LinkValue", value), ("SegmentBeginTime", 0.5), ("SegmentLength", 2.0)].iter().for_each(|(name, value)| float(&tags, &mut events, name, *value));
        tags.name(&mut events, "None");
    }
    tags.structures(&mut w, "Notifies", "AnimNotifyEvent", 3, &events.0);
    tags.name(&mut w, "None");
    w.i32(0);
    exported(if composite { -7 } else { -4 }, w.0, 522)
}

/// Returns the `.uasset` and the `.uexp` of the skeleton that a [`skeletal_mesh`](crate::skeletal_mesh) has.
pub fn skeleton_alone() -> (Vec<u8>, Vec<u8>) {
    let (names, mut w) = (names(), W::default());
    Tagged(&names).name(&mut w, "None");
    w.i32(0);
    skeleton(&mut w, &names);
    exported(-5, w.0, 522)
}

fn names() -> Vec<&'static str> {
    [&NAMES[..], &MORE].concat()
}

fn exported(class: i32, data: Vec<u8>, version: i32) -> (Vec<u8>, Vec<u8>) {
    let exports = [Export { class, outer: 0, name: "Hat_Nod", flags: 0, data }, Export { class: 0, outer: 1, name: "Notify", flags: 0, data: Vec::new() }];
    package_of(&names(), &IMPORTS, &exports, 2, version, None)
}

fn float(tags: &Tagged, w: &mut W, name: &str, value: f32) {
    tags.head(w, name, "FloatProperty", 4, None);
    w.f32(value);
}

fn object(tags: &Tagged, w: &mut W, name: &str, reference: i32) {
    tags.head(w, name, "ObjectProperty", 4, None);
    w.i32(reference);
}

fn name(tags: &Tagged, w: &mut W, name: &str, value: &str) {
    tags.head(w, name, "NameProperty", 8, None);
    tags.name(w, value);
}

fn chosen(tags: &Tagged, w: &mut W, name: &str, kind: &str, value: &str) {
    tags.head(w, name, "ByteProperty", 8, Some(kind));
    tags.name(w, value);
}
