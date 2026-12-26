// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::io::Write;

use given::in_turn;
use urtext_unreal::assets::{Lod, Place, Slot};
use urtext_unreal::names::game_path;
use urtext_unreal::{DataTable, Game, Header, Material, Object, Package, Property, ReadAt, Reference, Refused, SkeletalMesh, StaticMesh, Texture, Value, Worker};

use crate::json::Json;
use crate::Done;

/// Writes what each package of `game` holds, an object of JSON a line, in the order of their paths.
pub fn packages<S: ReadAt>(game: &Game<S>, threads: usize, out: &mut impl Write) -> std::io::Result<Done> {
    let mut paths = game.files().packages();
    paths.sort_unstable();
    let mut refused = 0;
    in_turn(&paths, threads, |(line, _): &(String, bool)| line.len(), |(worker, json): &mut (Worker, Json), path| package(game, path, worker, json), |(line, was)| {
        refused += usize::from(was);
        writeln!(out, "{line}")
    })?;
    Ok(Done { found: paths.len(), refused })
}

// The package at `path`, and whether something of it was refused.
fn package<S: ReadAt>(game: &Game<S>, path: &str, worker: &mut Worker, json: &mut Json) -> (String, bool) {
    let read = game.package(path, worker).and_then(|opened| opened.ok_or(Refused::Short)?.load());
    let mut refused = false;
    json.object(|json| {
        json.name("file").text(path);
        match read {
            Ok(loaded) => refused = held(json, path, &loaded.package),
            Err(why) => refused = told(json, &why),
        }
    });
    if json.is_full() {
        json.take();
        json.object(|json| {
            json.name("file").text(path);
            json.name("refused").text("it is more than a line may take");
        });
        refused = true;
    }
    (json.take(), refused)
}

fn held(json: &mut Json, path: &str, package: &Package) -> bool {
    let header = package.header();
    let mut refused = false;
    let stem = &path[..path.rfind('.').unwrap_or(path.len())];
    if let Some(name) = header.path().map(String::from).or_else(|| game_path(stem)) {
        json.name("package").text(&name);
    }
    json.name("imports").array(|json| header.imports().for_each(|import| reference(json, header, &import)));
    json.name("exports").array(|json| {
        for object in package.objects() {
            json.object(|json| {
                json.name("name").text(&object.name());
                if let Some(class) = object.class() {
                    json.name("class").text(class);
                }
                if let Some(outer) = object.outer() {
                    json.name("in").text(&outer.name());
                }
                refused |= stated(json, object);
                refused |= asset(json, object);
            });
        }
    });
    refused
}

// The asset `object` is, where it is one that is read.
fn asset(json: &mut Json, object: Object) -> bool {
    let header = object.header();
    let mut refused = seen(json, "texture", Texture::read(object), texture);
    refused |= seen(json, "material", Material::read(object), |json, material| {
        if let Some(parent) = &material.parent {
            reference(json.name("parent"), header, parent);
        }
        json.name("textures").array(|json| {
            for bound in &material.textures {
                json.object(|json| {
                    json.name("name").text(&bound.name);
                    if let Some(texture) = &bound.texture {
                        reference(json.name("texture"), header, texture);
                    }
                });
            }
        });
        json.name("switches").object(|json| material.switches.iter().for_each(|switch| json.name(&switch.name).plain(switch.on)));
    });
    refused |= seen(json, "skeletal mesh", SkeletalMesh::read(object), |json, mesh| {
        slots(json, &mesh.slots);
        json.name("bones").array(|json| mesh.skeleton.iter().for_each(|bone| json.text(&bone.name)));
        levels(json, &mesh.lods);
    });
    refused |= seen(json, "static mesh", StaticMesh::read(object), |json, mesh| {
        slots(json, &mesh.slots);
        json.name("nanite").plain(mesh.nanite);
        levels(json, &mesh.lods);
    });
    refused
}

fn told(json: &mut Json, why: &Refused) -> bool {
    json.name("refused").text(&why.to_string());
    true
}

fn seen<T>(json: &mut Json, name: &str, read: Result<Option<T>, Refused>, write: impl FnOnce(&mut Json, &T)) -> bool {
    match read {
        Ok(None) => false,
        Ok(Some(held)) => {
            json.name(name).object(|json| write(json, &held));
            false
        }
        Err(why) => {
            json.name(name).object(|json| _ = told(json, &why));
            true
        }
    }
}

// What `object` states of itself.
fn stated(json: &mut Json, object: Object) -> bool {
    match object.properties() {
        Ok(held) => fields(json.name("properties"), object.header(), &held),
        Err(why) => return told(json, &why),
    }
    match DataTable::read(object) {
        Ok(Some(table)) => json.name("rows").object(|json| table.rows.iter().for_each(|row| fields(json.name(&row.name), object.header(), &row.properties))),
        Ok(None) => {}
        Err(why) => return told(json, &why),
    }
    false
}

fn fields(json: &mut Json, package: &Header, held: &[Property]) {
    json.object(|json| {
        for property in held {
            match property.index {
                0 => json.name(&property.name),
                n => json.name(&format!("{}[{n}]", property.name)),
            };
            value(json, package, &property.value);
        }
    });
}

fn value(json: &mut Json, package: &Header, held: &Value) {
    match held {
        Value::Bool(on) => json.plain(on),
        Value::Int(n) => json.plain(n),
        Value::Unsigned(n) => json.plain(n),
        Value::Float(n) => json.number(*n),
        Value::Double(n) => json.number(*n),
        Value::Name(text) | Value::Text(text) | Value::Soft(text) => json.text(text),
        Value::Object(None) | Value::Optional(None) => json.null(),
        Value::Object(Some(object)) => reference(json, package, object),
        Value::Optional(Some(inner)) => value(json, package, inner),
        Value::Guid(guid) => json.text(&guid.to_string()),
        Value::Numbers(held) => json.object(|json| held.iter().for_each(|(name, number)| if held.single() { json.name(name).number(number as f32) } else { json.name(name).number(number) })),
        Value::Struct(held) => fields(json, package, held),
        Value::Array(held) => json.array(|json| held.iter().for_each(|element| value(json, package, element))),
        Value::Bytes(bytes) => json.array(|json| bytes.iter().for_each(|byte| json.plain(byte))),
        Value::Map(held) => json.array(|json| {
            for (key, inner) in held {
                json.array(|json| {
                    value(json, package, key);
                    value(json, package, inner);
                });
            }
        }),
        Value::Unread(kind) => json.object(|json| json.name("unread").text(kind)),
        other => json.object(|json| json.name("unread").text(&format!("{other:?}"))),
    }
}

fn reference(json: &mut Json, package: &Header, held: &Reference) {
    json.object(|json| match held {
        Reference::Imported { class, package, name, .. } => {
            json.name("package").text(package);
            json.name("name").text(name);
            if let Some(class) = class {
                json.name("class").text(class);
            }
        }
        Reference::Exported(n) => json.name("export").text(&package.exports().get(*n).map_or("".into(), |export| package.spelled(export.name))),
        _ => json.name("unlinked").plain(true),
    });
}

fn texture(json: &mut Json, texture: &Texture) {
    json.name("format").text(&texture.format);
    json.name("srgb").plain(texture.srgb);
    json.name("levels").array(|json| {
        for level in &texture.levels {
            json.object(|json| {
                json.name("width").plain(level.width);
                json.name("height").plain(level.height);
                place(json, level.place);
            });
        }
    });
}

fn slots(json: &mut Json, slots: &[Slot]) {
    json.name("slots").array(|json| {
        for slot in slots {
            json.object(|json| {
                json.name("name").text(&slot.name);
                if let Some(material) = &slot.material {
                    json.name("material").text(material);
                }
            });
        }
    });
}

fn levels(json: &mut Json, lods: &[Lod]) {
    json.name("levels").array(|json| {
        for lod in lods {
            json.object(|json| {
                place(json, lod.place);
                json.name("sections").array(|json| {
                    for section in &lod.sections {
                        json.object(|json| {
                            json.name("slot").plain(section.slot);
                            json.name("first").plain(section.first);
                            json.name("indices").plain(section.count);
                            json.name("vertices").plain(section.vertices);
                        });
                    }
                });
            });
        }
    });
}

fn place(json: &mut Json, place: Place) {
    let (file, len) = match place {
        Place::Uexp(_, len) => (".uexp", len),
        Place::Ubulk(_, len) => (".ubulk", len),
        Place::Uptnl(_, len) => (".uptnl", len),
        _ => return json.name("held").null(),
    };
    json.name("held").text(file);
    json.name("bytes").plain(len);
}

#[cfg(test)]
mod tests {
    use super::*;
    use urtext_unreal::{archives, All, Departures, Keys, Mounted, PakDepartures};
    use urtext_unreal_fixtures::{data_table, header_len, pak, package as cooked, texture, Bulk, Export, File, Material};

    #[test]
    fn a_package_is_a_line_of_what_it_holds_or_of_why_that_is_not_read() {
        let stored = |path, data| File { path, data, compressed: false, encrypted: None };
        let data = texture(false, None, &[(64, Bulk::Ubulk { at: 0, len: 90, fixed: false }), (32, Bulk::Unused)], false, header_len(1));
        let (uasset, uexp) = cooked(&[Export { class: -1, outer: 0, name: "T_Skin", flags: 0, data }], 1, 522, None);
        let (table, rows) = data_table("Hat", &[("101", "/Game/Body/SK_Hat.SK_Hat")]);
        let (hair, set) = Material { class: "MaterialInstanceConstant", parent: -2, textures: vec![("BaseColor", -4), ("NormalMap", 0)], switches: vec![("NormalMap", true, true)], ..Material::default() }.package();
        let files = [stored("Client/Content/T.uasset", uasset.clone()), stored("Client/Content/T.uexp", uexp), stored("Client/Content/Lone.uasset", uasset), stored("Client/Content/D.uasset", table), stored("Client/Content/D.uexp", rows), stored("Client/Content/M.uasset", hair), stored("Client/Content/M.uexp", set)];
        let mut mounted = Mounted::default();
        let archive = archives([("a.pak".to_string(), pak(&files, false, None).bytes)]).remove(0);
        archive.open(&Keys::default(), PakDepartures::STOCK, &All).expect("opens");
        mounted.mount(archive);
        let mut out = Vec::new();
        let Done { found, refused } = packages(&Game::new(mounted, Departures::STOCK), 2, &mut out).expect("written");
        assert_eq!((found, refused), (4, 1));
        let lines = String::from_utf8(out).expect("text");
        let [table, lone, hair, texture] = lines.lines().collect::<Vec<_>>()[..] else { panic!("{lines}") };
        assert!(table.ends_with(r#""class":"DataTable","properties":{"RowStruct":null},"rows":{"101":{"Count":1,"Hat":"/Game/Body/SK_Hat.SK_Hat"}}}]}"#), "{table}");
        assert!(hair.contains(r#""material":{"parent":{"package":"/Game/Body/MI_Base","name":"MI_Base","class":"MaterialInstanceConstant"},"#), "{hair}");
        assert!(hair.ends_with(r#""textures":[{"name":"BaseColor","texture":{"package":"/Game/Body/T_Hair_D","name":"T_Hair_D","class":"Texture2D"}},{"name":"NormalMap"}],"switches":{"NormalMap":true}}}]}"#), "{hair}");
        assert_eq!(lone, r#"{"file":"Client/Content/Lone.uasset","refused":"it ends before what it states"}"#);
        assert!(texture.starts_with(r#"{"file":"Client/Content/T.uasset","package":"/Game/T","imports":["#), "{texture}");
        assert!(texture.ends_with(r#""texture":{"format":"PF_BC7","srgb":true,"levels":[{"width":64,"height":64,"held":".ubulk","bytes":90},{"width":32,"height":32,"held":null}]}}]}"#), "{texture}");
    }
}
