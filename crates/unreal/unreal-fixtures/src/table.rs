// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::package::{package_of, Export, Import};
use crate::{Tagged, W};

/// Returns the `.uasset` and the `.uexp` of a data table. Each of `rows` is a row's name and the path of an asset,
/// which `field` holds as a soft reference beside a `Count` of 1.
pub fn data_table(field: &'static str, rows: &[(&'static str, &'static str)]) -> (Vec<u8>, Vec<u8>) {
    let mut names = vec!["None", "Package", "DataTable", "DT_Fixture", "RowStruct", "ObjectProperty", "Count", "IntProperty", "SoftObjectProperty", field];
    names.extend(rows.iter().flat_map(|(name, asset)| [*name, *asset]));
    let p = Tagged(&names);
    let mut w = W::default();
    p.head(&mut w, "RowStruct", "ObjectProperty", 4, None);
    w.i32(0);
    p.name(&mut w, "None");
    w.i32(0).i32(rows.len() as i32);
    for (name, asset) in rows {
        p.name(&mut w, name);
        p.head(&mut w, "Count", "IntProperty", 4, None);
        w.i32(1);
        p.head(&mut w, field, "SoftObjectProperty", 12, None);
        p.name(&mut w, asset);
        w.i32(0);
        p.name(&mut w, "None");
    }
    let imports = [Import { class: "Package", outer: 0, name: "Package" }, Import { class: "None", outer: -1, name: "DataTable" }];
    package_of(&names, &imports, &[Export { class: -2, outer: 0, name: "DT_Fixture", flags: 0, data: w.0 }], 1, 522, None)
}

/// Returns the `.uasset` and the `.uexp` of a package without exports, which imports an object of `class` from each
/// package of `paths`.
pub fn importing(class: &'static str, paths: &[&'static str]) -> (Vec<u8>, Vec<u8>) {
    let leaf = |path: &'static str| path.rsplit('/').next().unwrap_or(path);
    let mut names = vec!["None", "Package"];
    for name in std::iter::once(class).chain(paths.iter().flat_map(|path| [*path, leaf(path)])) {
        if !names.contains(&name) {
            names.push(name);
        }
    }
    let imports: Vec<Import> = paths
        .iter()
        .enumerate()
        .flat_map(|(at, path)| [Import { class: "Package", outer: 0, name: path }, Import { class, outer: -(2 * at as i32) - 1, name: leaf(path) }])
        .collect();
    package_of(&names, &imports, &[], 0, 522, None)
}
