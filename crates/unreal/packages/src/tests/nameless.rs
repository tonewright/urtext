// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::{find_value, DataTable, Departures, Material, Mappings, Numbers, Header, Package, Property, Reference, Refused, Shared, TextureParameter, Value};
use urtext_unreal_fixtures::{complete, nameless, scripts, Bundle, Engine, Held, Shown, Slot, Typed, Usmap, W};

const BYTE: Typed = Typed::Plain(0);
const INT: Typed = Typed::Plain(2);
const NAME: Typed = Typed::Plain(5);
const TEXT: Typed = Typed::Plain(11);
const OBJECT: Typed = Typed::Plain(4);
const BLEND: Typed = Typed::Enum(&BYTE, "EBlend");
const HAT: Typed = Typed::Struct("Hat");
const PARAMETER: Typed = Typed::Struct("TextureParameterValue");
const NAMES: [&str; 6] = ["None", "Felt", "/Game/Hats/T_Felt", "T_Felt", "BaseColor", "Row"];
const LONG: &str = match std::str::from_utf8(&[b'A'; 500]) {
    Ok(name) => name,
    Err(_) => panic!(),
};

// Only the mappings made for 5.0 state an engine version.
fn usmap_of(engine: Engine, slots: Vec<Slot>) -> Usmap {
    Usmap { stated: (engine == Engine::Five0).then_some((522, 1004)), ..usmap(slots) }
}

fn usmap(slots: Vec<Slot>) -> Usmap {
    let hat = vec![(0, 1, "Brim", INT), (1, 1, "Crown", INT)];
    let parameter = vec![(0, 1, "ParameterInfo", Typed::Struct("MaterialParameterInfo")), (1, 1, "ParameterValue", OBJECT)];
    Usmap {
        enums: vec![("EBlend", vec![(0, "Opaque"), (1, "Masked"), (1, "Holed")])],
        structs: vec![
            ("Lamp", None, slots.iter().map(|slot| slot.0 + u16::from(slot.1)).max().unwrap_or(0), slots),
            ("Hat", None, 2, hat),
            ("MaterialInstanceConstant", None, 4, vec![(0, 1, "Parent", OBJECT), (1, 1, "TextureParameterValues", Typed::Array(&PARAMETER)), (2, 1, "StaticParametersRuntime", Typed::Struct("Switches")), (3, 1, "BasePropertyOverrides", Typed::Struct("Overrides"))]),
            ("Overrides", None, 2, vec![(0, 1, "bOverride_BlendMode", Typed::Plain(1)), (1, 1, "BlendMode", BLEND)]),
            ("Switches", None, 1, vec![(0, 1, "StaticSwitchParameters", Typed::Array(&Typed::Struct("Switch")))]),
            ("Switch", None, 2, vec![(0, 1, "ParameterInfo", Typed::Struct("MaterialParameterInfo")), (1, 1, "Value", Typed::Plain(1))]),
            ("TextureParameterValue", None, 2, parameter),
            ("MaterialParameterInfo", None, 1, vec![(0, 1, "Name", NAME)]),
            ("DataTable", None, 1, vec![(0, 1, "RowStruct", OBJECT)]),
        ],
        ..Usmap::default()
    }
}

// An empty `class` makes an object without a class.
fn in_package<T>(engine: Engine, class: &'static str, usmap: Option<&Usmap>, data: &[u8], seen: impl FnOnce(&'static Package<'static>) -> T) -> T {
    let (five, names, load) = scripts(&["/Script/Engine", "/Script/Engine/Lamp", "/Script/Engine/MaterialInstanceConstant", "/Script/Engine/DataTable", "/Script/Engine/Hat"]);
    let scripts = if engine == Engine::Four { crate::Scripts::read_apart(&names, &load) } else { crate::Scripts::read(&five) }.expect("reads");
    let shown = |class: &'static str| Shown { name: "Made", outer: Held::Nothing, class: if class.is_empty() { Held::Nothing } else { Held::Script(class) }, public: None, flags: 0, data: data.to_vec() };
    let bundle = Bundle {
        engine,
        names: [&NAMES[..], &[LONG]].concat(),
        flags: if usmap.is_some() { 0x2000 } else { 0 },
        packages: vec!["/Game/Hats/T_Felt"],
        imports: vec![Held::Package(0, "T_Felt"), Held::Script("/Script/Engine/Hat")],
        exports: vec![shown(class)],
        ..Bundle::default()
    };
    let bytes: &[u8] = bundle.bytes().leak();
    let package = Header::in_container(bytes, Shared { scripts: Some(Box::leak(Box::new(scripts))), imported: None }, &Departures::STOCK).expect("reads");
    let mappings = usmap.map(|usmap| &*Box::leak(Box::new(Mappings::read(&usmap.bytes()).expect("reads"))));
    let package = if let Some(mappings) = mappings { package.with_mappings(mappings) } else { package };
    seen(Box::leak(Box::new(Package::new(package, bytes))))
}

fn read(engine: Engine, slots: Vec<Slot>, data: &[u8]) -> Result<Vec<Property<'static>>, Refused> {
    in_package(engine, "/Script/Engine/Lamp", Some(&usmap_of(engine, slots)), data, |package| package.object(0).expect("an object").properties())
}

fn named(name: &str) -> u32 {
    NAMES.iter().position(|held| *held == name).expect("a fixture name") as u32 + 1
}

fn value(engine: Engine, typed: Typed, bytes: &[u8]) -> Result<Value<'static>, Refused> {
    let whole = |rest: &[u8]| [&nameless(&[(0, false), (1, false)])[..], rest, &7i32.to_le_bytes()].concat();
    let mut read = read(engine, vec![(0, 1, "It", typed), (1, 1, "After", INT)], &whole(bytes))?;
    assert_eq!((read.len(), &read[1].value), (2, &Value::Int(7)), "what follows it reads");
    Ok(read.remove(0).value)
}

#[test]
fn a_property_without_a_name_is_told_by_its_number_and_one_of_zeros_has_no_bytes() {
    // Counts that need a zero mask of one byte, of two and of words, and that pass a run's 127 and a gap's 127.
    for count in [1u16, 8, 9, 16, 17, 127, 128, 300] {
        let slots: Vec<(u32, bool)> = (0..u32::from(count)).map(|n| (if n > 5 { n + 200 } else { n }, n % 3 == 1)).collect();
        let whole = slots.iter().filter(|(_, zero)| !zero).fold(nameless(&slots), |bytes, (slot, _)| [bytes, slot.to_le_bytes().to_vec()].concat());
        let wide = (0..510).map(|n| (n, 1, "Wide", INT)).collect();
        let read = read(Engine::Five4, wide, &whole).expect("reads");
        let held: Vec<Value> = slots.iter().map(|&(slot, zero)| Value::Int(if zero { 0 } else { slot.into() })).collect();
        assert_eq!(read.into_iter().map(|property| property.value).collect::<Vec<_>>(), held, "{count}");
    }
    assert_eq!(read(Engine::Five4, vec![], &nameless(&[])), Ok(vec![]));
    assert_eq!(read(Engine::Five4, vec![], &nameless(&[(3, true)])), Ok(vec![]), "a number of none, of zeros");
    assert_eq!(read(Engine::Five4, vec![], &nameless(&[(3, false)])), Err(Refused::Malformed("the number of a property")));
}

#[test]
fn every_kind_of_value_reads_to_its_end_by_its_mappings() {
    let int = |n: i32| n.to_le_bytes().to_vec();
    let text = |text: &str| [int(text.len() as i32 + 1), text.as_bytes().to_vec(), vec![0]].concat();
    let name = |name| [named(name).to_le_bytes(), [0; 4]].concat();
    let hat = |brim: i32| [nameless(&[(0, false)]), int(brim)].concat();
    let brimmed = |brim| Value::Struct(vec![Property { name: "Brim".into(), stored: None, index: 0, value: Value::Int(brim) }]);
    let felt = || Value::Object(Some(Reference::Imported { class: None, package: "/Game/Hats/T_Felt".into(), name: "T_Felt".into() }));
    let localized = |kind: i8, rest: Vec<u8>| [int(0), vec![kind as u8], rest].concat();
    let numbers = |names, held| Value::Numbers(Numbers { names, held, single: false });
    let singles = |names, held| Value::Numbers(Numbers { names, held, single: true });
    let cases = [
        (Typed::Plain(1), vec![1], Value::Bool(true)),
        (Typed::Plain(7), 1.5f64.to_le_bytes().to_vec(), Value::Double(1.5)),
        (Typed::Plain(18), u64::MAX.to_le_bytes().to_vec(), Value::Unsigned(u64::MAX)),
        (NAME, name("Felt"), Value::Name("Felt".into())),
        (Typed::Plain(10), text("Hat"), Value::Text("Hat".into())),
        (Typed::Plain(29), [int(3), b"Hat".to_vec()].concat(), Value::Text("Hat".into())),
        (OBJECT, int(-1), felt()),
        (Typed::Enum(&BYTE, "EBlend"), vec![1], Value::Name("EBlend::Masked".into())),
        (Typed::Enum(&INT, "EBlend"), int(9), Value::Int(9)),
        (Typed::Enum(&Typed::Plain(18), "EBlend"), 1u64.to_le_bytes().to_vec(), Value::Name("EBlend::Masked".into())),
        // Except as a property of its own, an enumeration's value is written as a name.
        (Typed::Array(&BLEND), [int(1), name("Felt")].concat(), Value::Array(vec![Value::Name("Felt".into())])),
        (Typed::Map(&BLEND, &BLEND), [int(0), int(1), name("Felt"), name("Row")].concat(), Value::Map(vec![(Value::Name("Felt".into()), Value::Name("Row".into()))])),
        (Typed::Optional(&BLEND), [int(1), name("Felt")].concat(), Value::Optional(Some(Box::new(Value::Name("Felt".into()))))),
        (Typed::Array(&Typed::Plain(23)), [int(2), vec![255, 1]].concat(), Value::Array(vec![Value::Int(-1), Value::Int(1)])),
        (Typed::Array(&BYTE), [int(2), vec![8, 9]].concat(), Value::Bytes(vec![8, 9])),
        (Typed::Array(&HAT), [int(2), hat(4), nameless(&[])].concat(), Value::Array(vec![brimmed(4), Value::Struct(vec![])])),
        (Typed::Set(&INT), [int(1), int(5), int(2), int(6), int(7)].concat(), Value::Array(vec![Value::Int(6), Value::Int(7)])),
        (Typed::Map(&NAME, &HAT), [int(0), int(1), name("Felt"), hat(3)].concat(), Value::Map(vec![(Value::Name("Felt".into()), brimmed(3))])),
        (Typed::Optional(&INT), [int(1), int(5)].concat(), Value::Optional(Some(Box::new(Value::Int(5))))),
        (Typed::Optional(&INT), int(0), Value::Optional(None)),
        (Typed::Plain(6), vec![0; 12], Value::Unread("DelegateProperty".into())),
        (Typed::Plain(13), [int(1), vec![0; 12]].concat(), Value::Unread("MulticastDelegateProperty".into())),
        (Typed::Plain(27), [int(1), vec![0; 12]].concat(), Value::Unread("FieldPathProperty".into())),
        (Typed::Struct("Vector"), [1.5f64, -2.0, 1e9].map(f64::to_le_bytes).concat(), numbers(&["X", "Y", "Z"], [1.5, -2.0, 1e9, 0.0])),
        (Typed::Struct("Rotator3f"), [90f32, 0.5, 0.0].map(f32::to_le_bytes).concat(), singles(&["Pitch", "Yaw", "Roll"], [90.0, 0.5, 0.0, 0.0])),
        (Typed::Struct("LinearColor"), [0.25f32, 0.5, 2.0, 1.0].map(f32::to_le_bytes).concat(), singles(&["R", "G", "B", "A"], [0.25, 0.5, 2.0, 1.0])),
        (Typed::Struct("Color"), vec![1, 2, 3, 255], numbers(&["B", "G", "R", "A"], [1.0, 2.0, 3.0, 255.0])),
        (Typed::Struct("IntPoint"), [int(-3), int(4)].concat(), numbers(&["X", "Y"], [-3.0, 4.0, 0.0, 0.0])),
        (Typed::Struct("UintVector4"), [int(-1), int(1), int(2), int(3)].concat(), numbers(&["X", "Y", "Z", "W"], [4_294_967_295.0, 1.0, 2.0, 3.0])),
        (Typed::Struct("Guid"), (1..=16).collect(), Value::Guid(crate::Guid(std::array::from_fn(|n| n as u8 + 1)))),
        (Typed::Struct("DateTime"), i64::MAX.to_le_bytes().to_vec(), Value::Int(i64::MAX)),
        (Typed::Struct("Box"), vec![0; 49], Value::Unread("Box".into())),
        (Typed::Struct("GameplayTagContainer"), [int(1), name("Felt")].concat(), Value::Unread("GameplayTagContainer".into())),
        (Typed::Struct("SkeletalMeshSamplingLODBuiltData"), [int(1), int(7), int(2), int(0), int(1), int(9)].concat(), Value::Unread("SkeletalMeshSamplingLODBuiltData".into())),
        (Typed::Struct("SkeletalMeshSamplingRegionBuiltData"), [int(0), int(1), int(7), int(0), int(0), int(9), int(1), int(5)].concat(), Value::Unread("SkeletalMeshSamplingRegionBuiltData".into())),
        (Typed::Struct("PerPlatformInt"), [int(1), int(5)].concat(), Value::Unread("PerPlatformInt".into())),
        (Typed::Struct("PerQualityLevelInt"), [int(1), int(5), int(1), int(0), int(5)].concat(), Value::Unread("PerQualityLevelInt".into())),
        (Typed::Struct("InstancedStruct"), [int(-2), int(3), vec![1; 3]].concat(), Value::Unread("InstancedStruct".into())),
        (Typed::Struct("MovieSceneFloatChannel"), [vec![0; 2], int(4), int(1), int(0), int(28), int(1), vec![0; 28], int(0), int(1), int(0), int(0), int(1)].concat(), Value::Unread("MovieSceneFloatChannel".into())),
        (Typed::Struct("FontData"), [int(1), int(0), text("Hat"), vec![0; 2], int(0)].concat(), Value::Unread("FontData".into())),
        (TEXT, localized(-1, int(0)), Value::Text("".into())),
        (TEXT, localized(0, [text("Shop"), text("Key"), text("A hat")].concat()), Value::Text("A hat".into())),
        (TEXT, localized(1, [localized(-1, [int(1), text("{n} hats")].concat()), int(1), text("n"), vec![0], vec![0; 8]].concat()), Value::Text("{n} hats".into())),
        (TEXT, localized(4, [vec![2], vec![0; 4], int(1), int(1), int(1), vec![0; 17], text("en")].concat()), Value::Unread("TextProperty".into())),
        (TEXT, localized(11, [name("Felt"), text("Key")].concat()), Value::Unread("TextProperty".into())),
    ];
    for (typed, bytes, held) in cases {
        assert_eq!(value(Engine::Five4, typed, &bytes), Ok(held.clone()));
        assert!(value(Engine::Five4, typed, &bytes[..bytes.len() - 1]).is_err(), "{held:?} cut short");
    }
    let soft = Typed::Plain(17);
    let path = Value::Soft("/Game/Hats/T_Felt.T_Felt".into());
    assert_eq!(value(Engine::Five4, soft, &[name("/Game/Hats/T_Felt"), name("T_Felt"), int(0)].concat()), Ok(path), "a path in two names");
    assert_eq!(value(Engine::Five0, soft, &[name("/Game/Hats/T_Felt"), int(0)].concat()), Ok(Value::Soft("/Game/Hats/T_Felt".into())));
    for (engine, name, len) in [
        (Engine::Four, "Box", 25),
        (Engine::Four, "MovieSceneFloatChannel", 2 + 8 + 8 + 4 + 4 + 8),
        (Engine::Five0, "MovieSceneFloatChannel", 2 + 8 + 8 + 4 + 4 + 8 + 4),
        (Engine::Five0, "InstancedStruct", 1 + 4 + 4),
        (Engine::Five4, "InstancedStruct", 4 + 4),
    ] {
        assert_eq!(value(engine, Typed::Struct(name), &vec![0; len]), Ok(Value::Unread(name.into())), "{engine:?}");
    }
    assert_eq!(value(Engine::Four, Typed::Struct("Vector"), &[1.5f32, -2.0, 4.0].map(f32::to_le_bytes).concat()), Ok(singles(&["X", "Y", "Z"], [1.5, -2.0, 4.0, 0.0])));
    assert_eq!(value(Engine::Five3, Typed::Struct("InstancedStruct"), &[0; 9]), Err(Refused::Unsure), "nothing tells 5.2 from 5.3");
}

#[test]
fn an_engine_a_package_does_not_state_is_its_mappings_where_it_could_be_and_a_path_it_decides_is_refused_without() {
    let path = [&nameless(&[(0, false)])[..], &named("/Game/Hats/T_Felt").to_le_bytes(), &[0; 4], &named("T_Felt").to_le_bytes(), &[0; 8]].concat();
    let read = |five| {
        let usmap = Usmap { stated: Some((522, five)), ..usmap(vec![(0, 1, "It", Typed::Plain(17))]) };
        in_package(Engine::Five0, "/Script/Engine/Lamp", Some(&usmap), &path, |package| package.object(0).expect("an object").properties()).map(|mut read| read.remove(0).value)
    };
    assert_eq!(read(1008), Ok(Value::Soft("/Game/Hats/T_Felt.T_Felt".into())));
    for unlike in [0, 1009, 1012, 1019] {
        assert_eq!(read(unlike), Err(Refused::Unsure), "{unlike}");
    }
}

#[test]
fn a_property_of_a_fixed_array_says_which_it_is() {
    let read = read(Engine::Five4, vec![(0, 4, "Layers", INT)], &[&nameless(&[(2, false)])[..], &9i32.to_le_bytes()].concat()).expect("reads");
    assert_eq!((&read[0].name[..], read[0].index, &read[0].value), ("Layers", 2, &Value::Int(9)));
}

#[test]
fn a_table_of_many_zeros_reads_and_an_object_may_take_more_memory_the_longer_it_is() {
    let columns: Vec<Slot> = (0..100).map(|n| (n, 1, "A_column_named_as_long_as_an_editors_is_33", INT)).collect();
    let mut of = usmap(vec![]);
    of.structs.push(("Wide", None, 100, columns));
    of.structs[0].2 = 2;
    of.structs[0].3 = vec![(0, 1, "Rows", Typed::Array(&Typed::Struct("Wide"))), (1, 1, "Paths", Typed::Array(&Typed::Plain(17)))];
    let read = |property: u32, rows: u32, row: Vec<u8>| {
        let data = [&nameless(&[(property, false)])[..], &rows.to_le_bytes(), &row.repeat(rows as usize)].concat();
        in_package(Engine::Five4, "/Script/Engine/Lamp", Some(&of), &data, |package| package.object(0).expect("an object").properties())
    };
    let zeros = nameless(&(0..100).map(|n| (n, true)).collect::<Vec<_>>());
    let Value::Array(rows) = &read(0, 3_000, zeros.clone()).expect("reads")[0].value else { panic!("an array") };
    assert_eq!((rows.len(), rows.iter().all(|row| matches!(row, Value::Struct(row) if row.len() == 100))), (3_000, true));
    let long = NAMES.len() as u32 + 1;
    let paths = read(1, 270_000, [long, 0, long, 0, 0].map(u32::to_le_bytes).concat()).expect("reads");
    assert!(matches!(&paths[0].value, Value::Array(paths) if paths.len() == 270_000));
    assert_eq!(read(0, 40_000, zeros), Err(Refused::Malformed("the size of an object once read")));
}

#[test]
fn a_value_nothing_says_the_end_of_is_refused_with_the_object_it_is_in() {
    assert_eq!(value(Engine::Five4, Typed::Struct("NiagaraVariable"), &[0; 90]), Err(Refused::Unsupported("the struct NiagaraVariable".into())));
    assert_eq!(value(Engine::Five4, Typed::Struct("Scarf"), &[0; 90]), Err(Refused::NoLayoutOf("Scarf".into())));
    assert_eq!(value(Engine::Five4, Typed::Plain(200), &[0; 90]), Err(Refused::unsupported("a property of an unknown type")));
    let read = |usmap, class| in_package(Engine::Five4, class, Some(&usmap), &[], |package| package.object(0).expect("an object").properties());
    assert_eq!(read(Usmap::default(), "/Script/Engine/Lamp"), Err(Refused::NoLayoutOf("Lamp".into())));
    assert_eq!(read(Usmap::default(), ""), Err(Refused::unsupported("a class or struct made in the game's editor")));
    let mut nameless = Bundle { flags: 0x2000, ..Bundle::default() };
    nameless.exports.push(Shown { name: "Made", outer: Held::Nothing, class: Held::Nothing, public: None, flags: 0, data: vec![] });
    let bytes = nameless.bytes();
    let package = Package::new(Header::in_container(&bytes, Shared::default(), &Departures::STOCK).expect("reads"), &bytes);
    assert_eq!((package.header().unversioned(), package.object(0).expect("an object").properties()), (true, Err(Refused::NoLayouts)));
}

#[test]
fn a_material_and_a_table_of_a_package_without_names_read_as_one_with_them() {
    let texture = [nameless(&[(0, false), (1, false)]), nameless(&[(0, false)]), named("BaseColor").to_le_bytes().to_vec(), vec![0; 4], (-1i32).to_le_bytes().to_vec()].concat();
    let instance = [nameless(&[(0, true), (1, false), (2, false)]), 1i32.to_le_bytes().to_vec(), texture].concat();
    let switch = [nameless(&[(0, false), (1, false)]), nameless(&[(0, false)]), named("Felt").to_le_bytes().to_vec(), vec![0; 4], vec![1]].concat();
    let instance = [instance, nameless(&[(0, false)]), 1i32.to_le_bytes().to_vec(), switch].concat();
    let read = in_package(Engine::Five4, "/Script/Engine/MaterialInstanceConstant", Some(&usmap(vec![])), &instance, |package| package.find(Material::read));
    let felt = Reference::Imported { class: None, package: "/Game/Hats/T_Felt".into(), name: "T_Felt".into() };
    let read = read.expect("reads").expect("one");
    assert_eq!(read.textures, [TextureParameter { name: "BaseColor".into(), texture: Some(felt), default: false }]);
    assert_eq!(read.switches, [crate::Switch { name: "Felt".into(), on: true }]);
    for (mode, stated, wanted) in [(vec![1, 1], false, "Masked"), (vec![1, 9], false, "9"), (vec![1], true, "BLEND_Opaque")] {
        let overrides = [nameless(&[(3, false)]), nameless(&[(0, false), (1, stated)]), mode].concat();
        let read = in_package(Engine::Five4, "/Script/Engine/MaterialInstanceConstant", Some(&usmap(vec![])), &overrides, |package| package.find(Material::read));
        assert_eq!(read.expect("reads").expect("one").blend.as_deref(), Some(wanted));
    }

    let row = [&named("Row").to_le_bytes()[..], &[0; 4], &nameless(&[(1, false)]), &9i32.to_le_bytes()].concat();
    let table = [&nameless(&[(0, false)])[..], &(-2i32).to_le_bytes(), &[0; 4], &1i32.to_le_bytes(), &row].concat();
    let read = in_package(Engine::Five4, "/Script/Engine/DataTable", Some(&usmap(vec![])), &table, |package| package.find(DataTable::read)).expect("reads").expect("a table").rows;
    assert_eq!((read.len(), &read[0].name[..], find_value(&read[0].properties, &["crown"])), (1, "Row", Some(&Value::Int(9))));
}

#[test]
fn a_tag_that_says_its_type_whole_reads_what_an_older_one_leaves_unsaid() {
    const KINDS: [&str; 11] = ["None", "MapProperty", "NameProperty", "StructProperty", "Hat", "/Script/Engine", "IntProperty", "Brim", "Hats", "BoolProperty", "Color"];
    let at = |name: &str| KINDS.iter().position(|held| *held == name).expect("a kind") as u32 + 1;
    let end = [at("None").to_le_bytes(), [0; 4]].concat();
    let mut hat = W::default();
    complete(&mut hat, at("Brim"), &[(at("IntProperty"), 0)], 4, 0x1 | 0x2 | 0x4);
    hat.i32(3).zeros(16).u8(2).zeros(5).i32(8).0.extend(&end);
    let map = [&0i32.to_le_bytes()[..], &1i32.to_le_bytes(), &at("Hat").to_le_bytes(), &[0; 4], &hat.0].concat();
    let mut w = W::default();
    w.u8(2).u8(0);
    complete(&mut w, at("Hats"), &[(at("MapProperty"), 2), (at("NameProperty"), 0), (at("StructProperty"), 1), (at("Hat"), 1), (at("/Script/Engine"), 0)], map.len(), 0);
    w.0.extend(map);
    complete(&mut w, at("Hat"), &[(at("BoolProperty"), 0)], 0, 0x10);
    // The engine's `Color`, an author's numbered struct of that name, and `Hat` with and without the native flag.
    for (number, name, flags) in [(0, "Color", 0x8), (2, "Color", 0), (0, "Hat", 0x8), (0, "Hat", 0)] {
        w.u32(at("Hat")).u32(0).u32(at("StructProperty")).u32(0).u32(1).u32(at(name)).u32(number).u32(0);
        let own = if (number, name) == (0, "Color") { &[1, 2, 3, 4] } else { &end[..] };
        w.i32(own.len() as i32).u8(flags).0.extend(own);
    }
    w.0.extend(end);
    let shown = Shown { name: "Made", outer: Held::Nothing, class: Held::Nothing, public: None, flags: 0, data: w.0 };
    let bytes = Bundle { engine: Engine::Five6, names: KINDS.to_vec(), exports: vec![shown], flags: 0, ..Bundle::default() }.bytes();
    let package = Package::new(Header::in_container(&bytes, Shared::default(), &Departures::STOCK).expect("reads"), &bytes);
    let read = package.object(0).expect("an object").properties().expect("reads");
    let Value::Map(pairs) = &read[0].value else { panic!("{read:?}") };
    let [(Value::Name(key), Value::Struct(hat))] = &pairs[..] else { panic!("{pairs:?}") };
    assert_eq!((&key[..], &hat[0].name[..], &hat[0].value, &read[1].value), ("Hat", "Brim", &Value::Int(8), &Value::Bool(true)));
    assert_eq!(hat[0].index, 3);
    let empty = Value::Struct(vec![]);
    assert_eq!(read[2..].iter().map(|property| property.value.clone()).collect::<Vec<_>>(), [Value::Numbers(Numbers { names: &["B", "G", "R", "A"], held: [1.0, 2.0, 3.0, 4.0], single: false }), empty.clone(), Value::Unread("Hat".into()), empty]);
}
