// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::sync::LazyLock;

use urtext_unity::{archives, Archive, Contents, Ranges, ScrambleTables, SerializedFile, Struct, Trees, Unpacker, Value};
use urtext_unity_fixtures::tables;

const MOST: u64 = 1 << 20;

/// Runs the reader of Unity's archives, and reads every small file in one. Its halves must make up the whole.
pub fn archive(input: &[u8]) -> bool {
    read(input, None)
}

/// Runs the reader of scrambled archives in the same way, with the tables that the seeds are scrambled by.
pub fn scrambled(input: &[u8]) -> bool {
    static TABLES: LazyLock<ScrambleTables> = LazyLock::new(|| ScrambleTables::new(&tables()).expect("are tables"));
    read(input, Some(&TABLES))
}

fn read(input: &[u8], tables: Option<&ScrambleTables>) -> bool {
    let mut unpacker = Unpacker::default();
    archives(&input, tables).is_ok_and(|archives| archives.iter().all(|archive| files(archive, input, &mut unpacker)))
}

fn files(archive: &Archive, input: &[u8], unpacker: &mut Unpacker) -> bool {
    let (mut contents, mut whole, mut half, mut read) = (Contents::new(archive, &input, unpacker), Vec::new(), Vec::new(), true);
    for entry in archive.entries().filter(|entry| entry.size() <= MOST) {
        let (mut member, size) = (contents.member(entry), entry.size() as usize);
        if member.range(0, size, &mut whole).is_err() {
            read = false;
            continue;
        }
        for (from, to) in [(0, size / 2), (size / 2, size)] {
            member.range(from as u64, to - from, &mut half).expect("reads as a part of the whole");
            assert!(half == whole[from..to]);
        }
        if entry.is_serialized() {
            _ = SerializedFile::read(&mut member, &Trees::default());
        }
    }
    read
}

/// Runs the reader of Unity's serialized files, and reads every value of the objects whose types it holds. A field must
/// be the same by name as in order, unless another has its name.
pub fn serialized(input: &[u8]) -> bool {
    let trees = Trees::default();
    let Ok(file) = SerializedFile::read(&mut &*input, &trees) else { return false };
    let mut bytes = Vec::new();
    for object in file.objects() {
        let Ok(tree) = file.tree(object.kind, &trees) else { continue };
        (&mut &*input).range(object.at, object.size as usize, &mut bytes).expect("lies in the file");
        if let Ok(held) = tree.object(&bytes) {
            let last = held.fields().last();
            if let Some((name, value)) = last.filter(|(name, _)| held.fields().filter(|field| field.0 == *name).count() == 1) {
                assert!(held.get(name).is_some_and(|found| same(found, value)));
            }
            fields(held);
        }
    }
    true
}

fn fields(held: Struct) {
    held.fields().for_each(|(_, value)| walk(value));
}

fn same(one: Value, other: Value) -> bool {
    match (one, other) {
        (Value::Struct(one), Value::Struct(other)) => one.fields().zip(other.fields()).all(|(one, other)| one.0 == other.0 && same(one.1, other.1)),
        (Value::Array(one), Value::Array(other)) => one.len() == other.len() && one.iter().zip(other).all(|(one, other)| same(one, other)),
        (one, other) => format!("{one:?}") == format!("{other:?}"),
    }
}

fn walk(value: Value) {
    match value {
        Value::Struct(held) => fields(held),
        Value::Array(held) => {
            assert_eq!(held.iter().count(), held.len());
            held.iter().for_each(walk);
        }
        _ => {}
    }
}
