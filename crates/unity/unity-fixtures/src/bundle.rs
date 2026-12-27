// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::{Node, Serialized, Typed, OBJECT};

/// The type tree of [`bundle`], class 142.
pub const BUNDLE: [Node; 20] = [
    Node::new(0, "AssetBundle", "Base", -1),
    Node::new(1, "string", "m_Name", -1),
    Node::new(2, "Array", "Array", -1).array().aligned(),
    Node::new(3, "int", "size", 4),
    Node::new(3, "char", "data", 1),
    Node::new(1, "map", "m_Container", -1),
    Node::new(2, "Array", "Array", -1).array(),
    Node::new(3, "int", "size", 4),
    Node::new(3, "pair", "data", -1),
    Node::new(4, "string", "first", -1),
    Node::new(5, "Array", "Array", -1).array().aligned(),
    Node::new(6, "int", "size", 4),
    Node::new(6, "char", "data", 1),
    Node::new(4, "AssetInfo", "second", 20),
    Node::new(5, "int", "preloadIndex", 4),
    Node::new(5, "int", "preloadSize", 4),
    Node::new(5, "PPtr<Object>", "asset", 12),
    Node::new(6, "int", "m_FileID", 4),
    Node::new(6, "SInt64", "m_PathID", 8),
    Node::new(1, "int", "m_RuntimeCompatibility", 4),
];

/// Returns an object stored by [`BUNDLE`], which gives each path to the object of a file and a number.
pub fn bundle(paths: &[(&str, i32, i64)]) -> Vec<u8> {
    let mut bytes = Vec::new();
    let text = |bytes: &mut Vec<u8>, text: &str| {
        bytes.extend((text.len() as u32).to_le_bytes());
        bytes.extend(text.bytes());
        bytes.resize(bytes.len().next_multiple_of(4), 0);
    };
    text(&mut bytes, "hats.ab");
    bytes.extend((paths.len() as u32).to_le_bytes());
    for (path, file, id) in paths {
        text(&mut bytes, path);
        bytes.extend([[0; 8].as_slice(), &file.to_le_bytes(), &id.to_le_bytes()].concat());
    }
    bytes.extend(1u32.to_le_bytes());
    bytes
}

impl Serialized {
    /// Returns the file of [`Serialized::hats`] with a third object, number 1, a bundle that gives `paths`.
    pub fn bundled(paths: &[(&str, i32, i64)]) -> Serialized {
        let mut file = Serialized::hats(21);
        file.objects.push((1, file.kinds.len() as u32, bundle(paths)));
        file.kinds.push(Typed { class: 142, hash: [3; 16], nodes: BUNDLE.to_vec() });
        file
    }

    /// Returns the file with one object of class 28 in place of its own: number `id`, stored by [`OBJECT`] and named `name`.
    pub fn of_one(self, id: i64, name: &str) -> Serialized {
        let kind = Typed { class: 28, hash: [1; 16], nodes: OBJECT.to_vec() };
        Serialized { kinds: vec![kind], objects: vec![(id, 0, crate::object(name.as_bytes()))], ..self }
    }
}
