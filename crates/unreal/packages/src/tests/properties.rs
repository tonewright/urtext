// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::{properties, rows, Departures, Package, Property, Reference, Refused, Value};
use urtext_unreal_fixtures::{data_table, package_of, Export, Import, Tagged, W};

const NAMES: [&str; 31] = [
    "None", "Package", "Actor", "A_Lamp", "/Game/Body/T_Mask", "T_Mask", "Texture2D", "Version", "IntProperty", "Blend", "EnumProperty",
    "EBlendMode", "EBlendMode::BLEND_Masked", "Filter", "StructProperty", "PartFilter", "Parts", "ArrayProperty", "NameProperty", "Head", "Hand",
    "bLit", "BoolProperty", "Masks", "ObjectProperty", "Sets", "Set", "Tint", "LinearColor", "Curves", "MapProperty",
];

fn read() -> Vec<Property<'static>> {
    let (p, mut w) = (Tagged(&NAMES), W::default());
    let named = |names: &[&str]| names.iter().fold(W::default(), |mut w, name| {
        p.name(&mut w, name);
        w
    }).0;
    p.head(&mut w, "Version", "IntProperty", 4, None);
    w.i32(6);
    p.head(&mut w, "Blend", "EnumProperty", 8, Some("EBlendMode"));
    p.name(&mut w, "EBlendMode::BLEND_Masked");
    let mut filter = W::default();
    p.array(&mut filter, "Parts", "NameProperty", 2, &named(&["Head", "Hand"]));
    p.boolean(&mut filter, "bLit", true);
    p.array(&mut filter, "Masks", "ObjectProperty", 2, &[(-2i32).to_le_bytes(), 0i32.to_le_bytes()].concat());
    p.name(&mut filter, "None");
    p.structure(&mut w, "Filter", "PartFilter", &filter.0);
    p.structure(&mut w, "Tint", "LinearColor", &[0; 16]);
    p.name(&mut w, "Curves");
    p.name(&mut w, "MapProperty");
    w.i32(4).i32(0).0.extend(named(&["IntProperty", "IntProperty"]));
    w.u8(0).i32(0);
    let mut set = W::default();
    p.head(&mut set, "Version", "IntProperty", 4, None);
    set.i32(7);
    p.structure(&mut set, "Filter", "PartFilter", &named(&["None"]));
    p.name(&mut set, "None");
    p.structures(&mut w, "Sets", "Set", 1, &set.0);
    p.name(&mut w, "None");
    w.i32(0);
    let imports = [Import { class: "Package", outer: 0, name: "/Game/Body/T_Mask" }, Import { class: "Texture2D", outer: -1, name: "T_Mask" }, Import { class: "None", outer: 0, name: "Actor" }];
    let (uasset, uexp) = package_of(&NAMES, &imports, &[Export { class: -3, outer: 0, name: "A_Lamp", flags: 0, data: w.0 }], 1, 522, None);
    let package = Box::leak(Box::new(Package::read(uasset.leak(), &Departures::STOCK).expect("reads")));
    properties(package, package.exported("Actor").expect("an actor"), &uexp).expect("its properties read")
}

fn find<'a, 'p>(read: &'a [Property<'p>], path: &str) -> Option<&'a Value<'p>> {
    crate::find(read, &path.split('.').collect::<Vec<_>>(), |property, name| property.name == *name)
}

fn imported<'a>(class: &'a str, path: &'a str) -> Value<'a> {
    let name = path.rsplit('/').next().unwrap_or(path).into();
    Value::Object(Some(Reference::Imported { class: Some(class.into()), package: path.into(), name }))
}

#[test]
fn an_objects_properties_read_by_their_tags_into_names_arrays_objects_and_structs_found_by_path() {
    let read = read();
    assert_eq!(find(&read, "Version"), Some(&Value::Int(6)));
    assert_eq!(find(&read, "Blend"), Some(&Value::Name("EBlendMode::BLEND_Masked".into())));
    assert_eq!(find(&read, "Filter.Parts"), Some(&Value::Array(vec![Value::Name("Head".into()), Value::Name("Hand".into())])));
    assert_eq!(find(&read, "Filter.bLit"), Some(&Value::Bool(true)));
    assert_eq!(find(&read, "Filter.Masks"), Some(&Value::Array(vec![imported("Texture2D", "/Game/Body/T_Mask"), Value::Object(None)])));
    let Some(Value::Array(sets)) = find(&read, "Sets") else { panic!("{read:?}") };
    let [Value::Struct(one)] = &sets[..] else { panic!("{sets:?}") };
    assert_eq!((find(one, "Version"), find(one, "Filter")), (Some(&Value::Int(7)), Some(&Value::Struct(Vec::new()))));
    assert_eq!([find(&read, "Version.Inner"), find(&read, "Filter.Missing"), find(&read, "Missing")], [None, None, None]);
}

#[test]
fn a_native_struct_and_a_map_are_kept_unread_by_their_kind_and_the_properties_after_them_still_read() {
    let read = read();
    assert_eq!(find(&read, "Tint"), Some(&Value::Unread("LinearColor".into())));
    assert_eq!(find(&read, "Curves"), Some(&Value::Unread("MapProperty".into())));
    assert!(matches!(find(&read, "Sets"), Some(Value::Array(_))));
}

#[test]
fn a_data_tables_rows_read_after_its_own_properties_each_its_name_and_the_asset_its_field_names() {
    let (uasset, uexp) = data_table("Hat", &[("101", "/Game/Body/SK_Hat.SK_Hat"), ("102", "/Game/Body/SK_Cap.SK_Cap")]);
    let package = Package::read(&uasset, &Departures::STOCK).expect("reads");
    let table = package.exported("DataTable").expect("a table");
    let read = rows(&package, table, &uexp).expect("its rows read");
    let held: Vec<_> = read.iter().map(|row| (&row.name[..], find(&row.properties, "Hat"))).collect();
    let soft = |path: &'static str| Value::Soft(path.into());
    assert_eq!(held, [("101", Some(&soft("/Game/Body/SK_Hat.SK_Hat"))), ("102", Some(&soft("/Game/Body/SK_Cap.SK_Cap")))]);
    assert_eq!(rows(&package, table, &uexp[..uexp.len() - 30]), Err(Refused::Short));
}

#[test]
fn structs_nested_deeper_than_any_objects_are_left_unread_and_do_not_exhaust_the_stack() {
    let p = Tagged(&NAMES);
    let mut nested = Vec::new();
    for _ in 0..2_000 {
        let mut one = W::default();
        p.structure(&mut one, "Filter", "PartFilter", &nested);
        p.name(&mut one, "None");
        nested = one.0;
    }
    let imports = [Import { class: "None", outer: 0, name: "Actor" }];
    let (uasset, uexp) = package_of(&NAMES, &imports, &[Export { class: -1, outer: 0, name: "A_Lamp", flags: 0, data: nested }], 1, 522, None);
    let package = Package::read(&uasset, &Departures::STOCK).expect("reads");
    let read = std::thread::scope(|threads| std::thread::Builder::new().stack_size(1 << 20).spawn_scoped(threads, || properties(&package, &package.exports()[0], &uexp)).unwrap().join());
    let (mut depth, mut at) = (0, read.expect("ends").expect("reads"));
    while let Some(Value::Struct(inner)) = at.pop().map(|property| property.value) {
        (depth, at) = (depth + 1, inner);
    }
    assert_eq!(depth, 65);
}

#[test]
fn a_struct_that_breaks_off_is_left_unread_and_what_it_held_is_no_property_of_what_it_lies_in() {
    let (p, mut inner, mut w) = (Tagged(&NAMES), W::default(), W::default());
    p.head(&mut inner, "Blend", "IntProperty", 4, None);
    inner.i32(7);
    p.name(&mut inner, "Head");
    p.structure(&mut w, "Filter", "PartFilter", &inner.0);
    p.head(&mut w, "Version", "IntProperty", 4, None);
    w.i32(6);
    p.name(&mut w, "None");
    let imports = [Import { class: "None", outer: 0, name: "Actor" }];
    let (uasset, uexp) = package_of(&NAMES, &imports, &[Export { class: -1, outer: 0, name: "A_Lamp", flags: 0, data: w.0 }], 1, 522, None);
    let package = Package::read(&uasset, &Departures::STOCK).expect("reads");
    let read = properties(&package, &package.exports()[0], &uexp).expect("reads");
    let held: Vec<_> = read.iter().map(|property| (&property.name[..], &property.value)).collect();
    assert_eq!(held, [("Filter", &Value::Unread("PartFilter".into())), ("Version", &Value::Int(6))]);
}
