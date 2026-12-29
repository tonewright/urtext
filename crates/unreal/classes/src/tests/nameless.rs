// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::{Material, Switch, TextureParameter};
use urtext_packages::{Departures, Header, Mappings, Package, Reference, Scripts, Shared};
use urtext_unreal_fixtures::{nameless, scripts, Bundle, Engine, Held, Shown, Typed, Usmap};

const NAMES: [&str; 5] = ["None", "Felt", "/Game/Hats/T_Felt", "T_Felt", "BaseColor"];
const INSTANCE: &str = "/Script/Engine/MaterialInstanceConstant";

fn mappings() -> Usmap {
    const OBJECT: Typed = Typed::Plain(4);
    const BOOLEAN: Typed = Typed::Plain(1);
    const INFO: Typed = Typed::Struct("MaterialParameterInfo");
    Usmap {
        enums: vec![("EBlend", vec![(0, "Opaque"), (1, "Masked")])],
        structs: vec![
            ("MaterialInstanceConstant", None, 4, vec![(0, 1, "Parent", OBJECT), (1, 1, "TextureParameterValues", Typed::Array(&Typed::Struct("TextureParameterValue"))), (2, 1, "StaticParametersRuntime", Typed::Struct("Switches")), (3, 1, "BasePropertyOverrides", Typed::Struct("Overrides"))]),
            ("Overrides", None, 2, vec![(0, 1, "bOverride_BlendMode", BOOLEAN), (1, 1, "BlendMode", Typed::Enum(&Typed::Plain(0), "EBlend"))]),
            ("Switches", None, 1, vec![(0, 1, "StaticSwitchParameters", Typed::Array(&Typed::Struct("Switch")))]),
            ("Switch", None, 2, vec![(0, 1, "ParameterInfo", INFO), (1, 1, "Value", BOOLEAN)]),
            ("TextureParameterValue", None, 2, vec![(0, 1, "ParameterInfo", INFO), (1, 1, "ParameterValue", OBJECT)]),
            ("MaterialParameterInfo", None, 1, vec![(0, 1, "Name", Typed::Plain(5))]),
        ],
        ..Usmap::default()
    }
}

fn read(data: Vec<u8>) -> Material {
    let scripts = Scripts::read(&scripts(&["/Script/Engine", INSTANCE]).0).expect("reads");
    let bundle = Bundle {
        engine: Engine::Five4,
        names: NAMES.to_vec(),
        flags: 0x2000,
        packages: vec!["/Game/Hats/T_Felt"],
        imports: vec![Held::Package(0, "T_Felt")],
        exports: vec![Shown { name: "Felt", outer: Held::Nothing, class: Held::Script(INSTANCE), public: None, flags: 0, data: [data, vec![0; 4]].concat() }],
        ..Bundle::default()
    };
    let (bytes, mappings) = (bundle.bytes(), Mappings::read(&mappings().bytes()).expect("reads"));
    let header = Header::in_container(&bytes, Shared { scripts: Some(&scripts), imported: None }, &Departures::STOCK).expect("reads").with_mappings(&mappings);
    Package::new(header, &bytes).find(Material::read).expect("reads").expect("an instance")
}

#[test]
fn an_instance_of_a_package_without_names_reads_as_one_with_them() {
    let info = |name: &str| [nameless(&[(0, false), (1, false)]), nameless(&[(0, false)]), (NAMES.iter().position(|held| *held == name).expect("a name") as u32 + 1).to_le_bytes().to_vec(), vec![0; 4]].concat();
    let one = 1i32.to_le_bytes();
    let textures = [&one[..], &info("BaseColor"), &(-1i32).to_le_bytes()].concat();
    let switches = [&nameless(&[(0, false)])[..], &one, &info("Felt"), &[1]].concat();
    let instance = read([nameless(&[(0, true), (1, false), (2, false)]), textures, switches].concat());
    assert_eq!(instance.textures, [TextureParameter { name: "BaseColor".into(), texture: Some(Reference::imported(None, "/Game/Hats/T_Felt", "T_Felt")), default: false }]);
    assert_eq!(instance.switches, [Switch { name: "Felt".into(), on: true }]);
    for (mode, zero, wanted) in [(vec![1, 1], false, "Masked"), (vec![1, 9], false, "9"), (vec![1], true, "BLEND_Opaque")] {
        let overridden = read([nameless(&[(3, false)]), nameless(&[(0, false), (1, zero)]), mode].concat());
        assert_eq!(overridden.blend.as_deref(), Some(wanted));
    }
}
