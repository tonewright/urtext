// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::versions::Versions;
use urtext_cursor::{Cursor, Refused};
use Native::*;

// The version Unreal 5.2 and 5.3 both state, which write one struct each its own way.
const UNTOLD: i32 = 1009;

/// How the engine writes a struct it does not write by its properties.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Native {
    // Numbers of eight bytes from Unreal 5 on and of four before, then bytes.
    Reals(usize, usize),
    Bytes(usize),
    // A path of an object, not imported.
    Soft,
    // Names after their count.
    Names,
    // Whether it is cooked, then a value of so many bytes.
    Platform(usize),
    // The same, and a value for each quality level after their count.
    Quality(usize),
    // So many lists of numbers of four bytes, one number, then so many lists.
    Lists(usize, usize),
    // The struct it holds, how many bytes it takes, then those.
    Instanced,
    // A curve of values of so many bytes over a sequence's frames.
    Channel(usize),
    Font,
    // How fast a sequence plays: a number, or a struct of its own that is not read.
    Warp,
    // Its own way, which this reader does not know.
    Unread,
}

// In the order of their names, whatever their case.
const NATIVE: [(&str, Native); 152] = [
    ("AnimationAttributeIdentifier", Unread), ("AttributeCurve", Unread), ("Box", Reals(6, 1)), ("Box2D", Reals(4, 1)), ("Box2f", Bytes(17)),
    ("Box3f", Bytes(25)), ("CacheEventTrack", Unread), ("CapsuleShape", Unread), ("ChaosClothSimulationLodModel", Unread), ("ClothLODData", Unread),
    ("ClothLODDataCommon", Unread), ("ClothTetherData", Unread), ("Color", Bytes(4)), ("ColorMaterialInput", Unread), ("CompressedRichCurve", Unread),
    ("ControlRigOverrideContainer", Unread), ("DataCacheDuplicatedObjectData", Unread), ("DateTime", Bytes(8)), ("DeprecateSlateVector2D", Bytes(8)),
    ("EdGraphPinType", Unread), ("ExpressionInput", Unread), ("FontCharacter", Unread), ("FontData", Font), ("FrameNumber", Bytes(4)),
    ("GameplayTagContainer", Names), ("GroomDataflowSettings", Unread), ("Guid", Bytes(16)), ("InstancedOverridablePropertyBag", Unread),
    ("InstancedPropertyBag", Unread), ("InstancedStruct", Instanced), ("InstancedStructArray", Unread), ("InstancedStructContainer", Unread),
    ("Int32Point", Bytes(8)), ("Int32Vector2", Bytes(8)), ("Int64Point", Bytes(16)), ("Int64Vector", Bytes(24)), ("Int64Vector2", Bytes(16)),
    ("Int64Vector4", Bytes(32)), ("IntPoint", Bytes(8)), ("IntVector", Bytes(12)), ("IntVector2", Bytes(8)), ("IntVector4", Bytes(16)),
    ("KeyHandleMap", Unread), ("LevelSequenceObjectReferenceMap", Unread), ("LinearColor", Bytes(16)), ("ManagedArrayCollection", Unread),
    ("MaterialAttributesInput", Unread), ("MaterialLayersFunctionsTree", Unread), ("MaterialOverrideNanite", Unread), ("Matrix", Reals(16, 0)),
    ("Matrix44f", Bytes(64)), ("MidiEvent", Unread), ("MovieSceneDoubleChannel", Channel(8)), ("MovieSceneDoubleValue", Unread),
    ("MovieSceneEvalTemplatePtr", Unread), ("MovieSceneEvaluationFieldEntityTree", Unread), ("MovieSceneEvaluationKey", Unread),
    ("MovieSceneEventParameters", Unread), ("MovieSceneFloatChannel", Channel(4)), ("MovieSceneFloatValue", Unread), ("MovieSceneFrameRange", Bytes(10)),
    ("MovieSceneSegment", Unread), ("MovieSceneSegmentIdentifier", Unread), ("MovieSceneSequenceID", Bytes(4)),
    ("MovieSceneSequenceInstanceDataPtr", Unread), ("MovieSceneSubSectionFieldData", Unread), ("MovieSceneSubSequenceTree", Unread),
    ("MovieSceneTimeWarpVariant", Warp), ("MovieSceneTrackFieldData", Unread), ("MovieSceneTrackIdentifier", Unread),
    ("MovieSceneTrackImplementationPtr", Unread), ("NameCurveKey", Unread), ("NavAgentSelector", Unread), ("NiagaraDataChannelVariable", Unread),
    ("NiagaraDataInterfaceGPUParamInfo", Unread), ("NiagaraVariable", Unread), ("NiagaraVariableBase", Unread), ("NiagaraVariableWithOffset", Unread),
    ("PannerDetails", Unread), ("PCGDataPtrWrapper", Unread), ("PCGPoint", Unread), ("PCGPointArray", Unread), ("PCGSourceDataContainer", Unread),
    ("PerPlatformBool", Platform(4)), ("PerPlatformERigLogicCalculationType", Unread), ("PerPlatformERigLogicFloatingPointType", Unread),
    ("PerPlatformFloat", Platform(4)), ("PerPlatformFrameRate", Platform(8)), ("PerPlatformFString", Unread), ("PerPlatformInt", Platform(4)),
    ("PerQualityLevelFloat", Quality(4)), ("PerQualityLevelInt", Quality(4)), ("Plane", Reals(4, 0)), ("Plane4d", Bytes(32)), ("Plane4f", Bytes(16)),
    ("Quat", Reals(4, 0)), ("Quat4d", Bytes(32)), ("Quat4f", Bytes(16)), ("RawAnimSequenceTrack", Unread), ("RelativeBodyAnnotationRef", Unread),
    ("RelativeBodyFrameData", Unread), ("RelativeBodyGraphData", Unread), ("RichCurveKey", Bytes(27)), ("RigVMPropertyBag", Unread),
    ("Rotator", Reals(3, 0)), ("Rotator3d", Bytes(24)), ("Rotator3f", Bytes(12)), ("ScalarMaterialInput", Unread),
    ("SectionEvaluationDataTree", Unread), ("ShaderValueTypeHandle", Unread), ("ShadingModelMaterialInput", Unread), ("SimpleCurveKey", Bytes(8)),
    ("SkeletalMeshSamplingLODBuiltData", Lists(2, 0)), ("SkeletalMeshSamplingRegionBuiltData", Lists(4, 1)), ("SmartName", Bytes(8)), ("SoftClassPath", Soft),
    ("SoftObjectPath", Soft), ("Sphere", Reals(4, 0)), ("Sphere3d", Bytes(32)), ("Sphere3f", Bytes(16)), ("Spline", Unread),
    ("StateTreeInstanceData", Unread), ("StringAssetReference", Soft), ("StringClassReference", Soft), ("StringCurveKey", Unread),
    ("Timespan", Bytes(8)), ("Transform3d", Unread), ("Transform3f", Bytes(40)), ("TwoVectors", Reals(6, 0)), ("TypedParameter", Unread),
    ("Uint32Point", Bytes(8)), ("Uint32Vector4", Bytes(16)), ("UInt64Point", Bytes(16)), ("UInt64Vector", Bytes(24)), ("UInt64Vector2", Bytes(16)),
    ("UInt64Vector4", Bytes(32)), ("UintVector", Bytes(12)), ("UintVector2", Bytes(8)), ("UintVector4", Bytes(16)), ("UniqueNetIdRepl", Unread),
    ("UniversalObjectLocatorFragment", Unread), ("Vector", Reals(3, 0)), ("Vector2D", Reals(2, 0)), ("Vector2f", Bytes(8)),
    ("Vector2MaterialInput", Unread), ("Vector3d", Bytes(24)), ("Vector3f", Bytes(12)), ("Vector4", Reals(4, 0)), ("Vector4d", Bytes(32)),
    ("Vector4f", Bytes(16)),
    ("VectorMaterialInput", Unread), ("WorldConditionQueryDefinition", Unread),
];

pub(crate) fn native(name: &str) -> Option<Native> {
    let folded = |text: &'static str| text.bytes().map(|b| b.to_ascii_lowercase());
    NATIVE.binary_search_by(|(held, _)| folded(held).cmp(name.bytes().map(|b| b.to_ascii_lowercase()))).ok().map(|at| NATIVE[at].1)
}

impl Native {
    /// Passes over one in `c`, as a package of `versions` writes it.
    pub(crate) fn pass(self, c: &mut Cursor, versions: Versions) -> Result<(), Refused> {
        match self {
            Reals(reals, bytes) => c.skip(if versions.five() { 8 } else { 4 } * reals + bytes)?,
            Bytes(bytes) => c.skip(bytes)?,
            Names => _ = c.list(8)?,
            Platform(bytes) if c.bool()? => c.skip(bytes)?,
            Quality(bytes) => {
                c.bool()?;
                c.skip(bytes)?;
                c.list(4 + bytes)?;
            }
            Lists(before, after) => {
                (0..before).try_for_each(|_| c.list(4).map(|_| ()))?;
                c.skip(4)?;
                (0..after).try_for_each(|_| c.list(4).map(|_| ()))?;
            }
            // Before 5.3 a byte comes first.
            Instanced => {
                let bare = match (versions.since(UNTOLD)?, versions.since(UNTOLD + 1)) {
                    (false, _) => false,
                    (true, Ok(true)) => true,
                    _ => return Err(Refused::Unsure),
                };
                c.skip(if bare { 4 } else { 1 + 4 })?;
                let bytes = c.count()?;
                c.skip(bytes)?;
            }
            Channel(bytes) => {
                c.skip(2)?;
                for _ in 0..2 {
                    let each = c.u32()? as usize;
                    c.list(each)?;
                }
                c.skip(bytes)?;
                c.bool()?;
                c.skip(8)?;
                if versions.five() {
                    c.bool()?;
                }
            }
            Font if c.bool()? => {
                if c.i32()? == 0 {
                    c.fstring()?;
                    c.skip(2)?;
                }
                c.skip(4)?;
            }
            Font => {}
            Warp if c.bool()? => c.skip(8)?,
            Platform(_) | Warp | Soft | Unread => return Err(Refused::Layout("a struct written its own way")),
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_native_struct_is_found_by_its_name_whatever_its_case() {
        for (name, how) in NATIVE {
            assert_eq!((native(&name.to_ascii_uppercase()), native(name)), (Some(how), Some(how)), "{name}");
        }
        assert_eq!([native("Transform"), native("Vector_NetQuantize")], [None, None]);
    }
}
