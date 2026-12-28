// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::model::Out;

/// A streamed frame: its time, and the curve and the cubic of each of its keys.
pub type MadeFrame = (f32, Vec<(u32, [f32; 4])>);

/// An animation clip, class 74.
#[derive(Clone, Debug)]
pub struct MadeClip {
    /// Whether it lacks the fields for what ACL packed, which the engine itself does not have.
    pub stock: bool,
    /// Whether it is a legacy clip, which has curves. Any other has what follows them.
    pub legacy: bool,
    /// The number of its wrap mode.
    pub wrap: i32,
    /// Its curves, each with the number of its list: rotations, compressed rotations, angles, translations, scales and
    /// other numbers.
    pub curves: Vec<(usize, MadeCurve)>,
    /// The time and the number of the object of each key of its curve of objects.
    pub pictures: Vec<(f32, i64)>,
    /// The seconds between which it plays.
    pub span: (f32, f32),
    /// Whether it starts again.
    pub loops: bool,
    /// What each run of numbers moves: a path, a property, a class, a kind and whether it is an object.
    pub bindings: Vec<[u32; 5]>,
    /// The numbers of the objects it refers to.
    pub objects: Vec<i64>,
    /// The clips and the database that ACL packed, and the count of their numbers.
    pub acl: (Vec<u8>, Vec<u8>, u32),
    /// The streamed frames, and the count of curves.
    pub streamed: (Vec<MadeFrame>, u32),
    /// The dense samples, and the count of curves.
    pub dense: (Vec<f32>, u32),
    /// The numbers that do not change.
    pub constant: Vec<f32>,
    /// The numbers that it was made against.
    pub reference: Vec<f32>,
    /// The time and the function of each event.
    pub events: Vec<(f32, &'static str)>,
    /// The offset, the size and the file of the samples, if they lie elsewhere.
    pub stream: (u32, u32, &'static str),
}

/// A curve of a legacy [`MadeClip`].
#[derive(Clone, Debug)]
pub struct MadeCurve {
    /// The path of the object it moves.
    pub path: &'static str,
    /// The property and the class, if it is of the last list.
    pub property: (&'static str, u32),
    /// Its keys: a time, then the value, the left slope and the right slope of all numbers, and a mode with the left and the
    /// right weights of all numbers.
    pub keys: Vec<(f32, Vec<f32>, u32, Vec<f32>)>,
    /// What it does before its first key and after its last, and the order of its rotations.
    pub modes: [u32; 3],
}

const VECTOR: &str = "vector\n  Array: Array, aligned\n    size: int\n    data: ";
const STRING: &str = "string\n  Array: Array, aligned\n    size: int\n    data: char";
const REFERENCE: &str = "\n  m_FileID: int\n  m_PathID: SInt64";

// A field, and below it the lines of its type, whose own fields are indented in `of`.
fn field(level: usize, name: &str, of: &str) -> String {
    of.lines().enumerate().map(|(n, line)| format!("{:1$}{2}{line}\n", "", level * 2, if n == 0 { format!("{name}: ") } else { String::new() })).collect()
}

fn list(level: usize, name: &str, of: &str, fields: &[(&str, &str)]) -> String {
    let fields: String = fields.iter().map(|(name, of)| field(level + 3, name, of)).collect();
    field(level, name, &format!("{VECTOR}{of}")) + &fields
}

/// Returns the layout of a [`MadeClip`], as a text that `Trees::supply` reads. The hash is its class, sixteen times.
pub fn clip_layout(stock: bool) -> String {
    let numbers = |of: &str, names: &str| format!("{of}{}", names.chars().map(|name| format!("\n  {name}: float")).collect::<String>());
    let (quaternion, vector) = (numbers("Quaternionf", "xyzw"), numbers("Vector3f", "xyz"));
    let curves = |name: &str, of: &str, number: &str, more: &[(&str, &str)]| {
        let key = [("time", "float"), ("value", number), ("inSlope", number), ("outSlope", number), ("weightedMode", "int"), ("inWeight", number), ("outWeight", number)];
        let modes: String = ["m_PreInfinity", "m_PostInfinity", "m_RotationOrder"].map(|name| field(5, name, "int")).concat();
        let more: String = more.iter().map(|(name, of)| field(4, name, of)).collect();
        list(1, name, of, &[("curve", "AnimationCurve")]) + &list(5, "m_Curve", "Keyframe", &key) + &modes + &more
    };
    let (script, object) = (format!("PPtr<MonoScript>{REFERENCE}"), format!("PPtr<Object>{REFERENCE}"));
    let property = [("attribute", STRING), ("path", STRING), ("classID", "int"), ("script", &script[..])];
    let acl = [field(4, "m_aclClip", "ACLClipWrapper"), field(5, "m_clipData", BYTES), field(5, "m_CurveCount", "unsigned int"), field(5, "m_databaseData", BYTES)].concat();
    let stream = [field(1, "m_StreamData", "StreamingInfo"), field(2, "offset", "unsigned int"), field(2, "size", "unsigned int"), field(2, "path", STRING)].concat();
    const BYTES: &str = "vector\n  Array: Array, aligned\n    size: int\n    data: UInt8";
    [
        "74 4a4a4a4a4a4a4a4a4a4a4a4a4a4a4a4a AnimationClip\n".to_string(),
        field(1, "m_Name", STRING),
        field(1, "m_Legacy", "bool, aligned"),
        curves("m_RotationCurves", "QuaternionCurve", &quaternion, &[("path", STRING)]),
        list(1, "m_CompressedRotationCurves", "CompressedAnimationCurve", &[("m_Path", STRING)]),
        curves("m_EulerCurves", "Vector3Curve", &vector, &[("path", STRING)]),
        curves("m_PositionCurves", "Vector3Curve", &vector, &[("path", STRING)]),
        curves("m_ScaleCurves", "Vector3Curve", &vector, &[("path", STRING)]),
        curves("m_FloatCurves", "FloatCurve", "float", &property),
        list(1, "m_PPtrCurves", "PPtrCurve", &[]),
        list(4, "curve", "PPtrKeyframe", &[("time", "float"), ("value", &object)]),
        property.iter().map(|(name, of)| field(4, name, of)).collect(),
        field(1, "m_SampleRate", "float"),
        field(1, "m_WrapMode", "int"),
        field(1, "m_MuscleClip", "ClipMuscleConstant"),
        field(2, "m_Clip", "OffsetPtr"),
        field(3, "data", "Clip"),
        field(4, "m_StreamedClip", "StreamedClip"),
        list(5, "data", "unsigned int", &[]),
        field(5, "curveCount", "unsigned int"),
        field(4, "m_DenseClip", "DenseClip"),
        field(5, "m_FrameCount", "int"),
        field(5, "m_CurveCount", "unsigned int"),
        field(5, "m_SampleRate", "float"),
        field(5, "m_BeginTime", "float"),
        list(5, "m_SampleArray", "float", &[]),
        field(4, "m_ConstantClip", "ConstantClip"),
        list(5, "data", "float", &[]),
        if stock { String::new() } else { acl },
        field(2, "m_StartTime", "float"),
        field(2, "m_StopTime", "float"),
        list(2, "m_ValueArrayReferencePose", "float", &[]),
        field(2, "m_LoopTime", "bool, aligned"),
        field(1, "m_ClipBindingConstant", "AnimationClipBindingConstant"),
        list(2, "genericBindings", "GenericBinding", &[("path", "unsigned int"), ("attribute", "unsigned int"), ("script", &object), ("typeID", "int"), ("customType", "UInt8"), ("isPPtrCurve", "UInt8, aligned")]),
        list(2, "pptrCurveMapping", &object.replace('\n', "\n    "), &[]),
        list(1, "m_Events", "AnimationEvent", &[("time", "float"), ("functionName", STRING), ("data", STRING), ("objectReferenceParameter", &object), ("floatParameter", "float"), ("intParameter", "int")]),
        if stock { String::new() } else { stream },
    ]
    .concat()
}

impl Default for MadeClip {
    fn default() -> Self {
        MadeClip {
            stock: false, legacy: false, wrap: 0, curves: Vec::new(), pictures: Vec::new(), span: (0.0, 1.0), loops: false, bindings: Vec::new(), objects: Vec::new(), acl: (Vec::new(), Vec::new(), 0),
            streamed: (Vec::new(), 0), dense: (Vec::new(), 0), constant: Vec::new(), reference: Vec::new(), events: Vec::new(), stream: (0, 0, ""),
        }
    }
}

impl MadeClip {
    /// The number of its samples in a second, and of its dense ones, which begin at a quarter of a second.
    pub const RATE: f32 = 8.0;

    /// Returns the object's bytes. Its name is `Nod`.
    pub fn bytes(&self) -> Vec<u8> {
        let mut out = Out::default();
        out.bytes("Nod").word(self.legacy.into());
        for list in 0..6 {
            let curves: Vec<_> = self.curves.iter().filter(|curve| curve.0 == list).map(|curve| &curve.1).collect();
            out.array(&curves, |out, curve| {
                if list != 1 {
                    out.array(&curve.keys, |out, (time, numbers, mode, weights)| _ = out.floats(&[*time]).floats(numbers).word(*mode).floats(weights));
                    curve.modes.iter().for_each(|&mode| _ = out.word(mode));
                }
                if list == 5 {
                    out.bytes(curve.property.0);
                }
                out.bytes(curve.path);
                if list == 5 {
                    out.word(curve.property.1).reference(0);
                }
            });
        }
        let pictures = if self.pictures.is_empty() { &[][..] } else { &[&self.pictures] };
        out.array(pictures, |out, keys| {
            out.array(keys, |out, &(time, id)| _ = out.floats(&[time]).reference(id));
            out.bytes("m_Sprite").bytes("Hat/Pin").word(212).reference(0);
        });
        out.floats(&[Self::RATE]).word(self.wrap as u32);
        let words = self.streamed.0.iter().flat_map(|(time, keys)| {
            let keys = keys.iter().flat_map(|(curve, cubic)| [*curve].into_iter().chain(cubic.map(f32::to_bits))).collect::<Vec<_>>();
            [time.to_bits(), keys.len() as u32 / 5].into_iter().chain(keys)
        });
        out.array(&words.collect::<Vec<_>>(), |out, &word| _ = out.word(word)).word(self.streamed.1);
        out.word(self.dense.0.len() as u32 / self.dense.1.max(1)).word(self.dense.1).floats(&[Self::RATE, 0.25]);
        let numbers = |out: &mut Out, numbers: &[f32]| _ = out.array(numbers, |out, &number| _ = out.floats(&[number]));
        numbers(&mut out, &self.dense.0);
        numbers(&mut out, &self.constant);
        if !self.stock {
            out.bytes(&self.acl.0).word(self.acl.2).bytes(&self.acl.1);
        }
        out.floats(&[self.span.0, self.span.1]);
        numbers(&mut out, &self.reference);
        out.word(self.loops.into());
        out.array(&self.bindings, |out, &[path, property, class, kind, object]| _ = out.word(path).word(property).reference(0).word(class).put([kind as u8, object as u8, 0, 0]));
        out.array(&self.objects, |out, &id| _ = out.reference(id));
        out.array(&self.events, |out, &(time, function)| _ = out.floats(&[time]).bytes(function).bytes("felt").reference(9).floats(&[0.5]).word(-3i32 as u32));
        if !self.stock {
            out.word(self.stream.0).word(self.stream.1).bytes(self.stream.2);
        }
        out.0
    }
}
