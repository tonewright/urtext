// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use urtext_unity::{Direct, Ranges, SerializedFile, Struct, Trees, Value};

/// Runs the reader of Unity's serialized files, and reads every value of the objects whose types it holds. A field must
/// be the same by name as in order, unless another has its name.
pub fn serialized(input: &[u8]) -> bool {
    let trees = Trees::default();
    let Ok(file) = SerializedFile::read(&mut Direct(input), &trees) else { return false };
    let mut bytes = Vec::new();
    for object in file.objects() {
        let Ok(tree) = file.tree(object.kind, &trees) else { continue };
        Direct(input).range(object.at, object.size as usize, &mut bytes).expect("lies in the file");
        if let Ok(held) = tree.object(&bytes) {
            let last = held.fields().last();
            if let Some((name, value)) = last.filter(|(name, _)| held.fields().filter(|field| field.0 == *name).count() == 1) {
                assert_eq!(format!("{:?}", held.get(name)), format!("{:?}", Some(value)));
            }
            fields(held);
        }
    }
    true
}

fn fields(held: Struct) {
    held.fields().for_each(|(_, value)| walk(value));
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
