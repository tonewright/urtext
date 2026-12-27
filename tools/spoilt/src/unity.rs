// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use urtext_unity::{Ranges, SerializedFile, Struct, Trees, Value};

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
