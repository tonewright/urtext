// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::out::Out;
use crate::Node;

/// The type tree of [`object`], which has a field of every form.
pub const OBJECT: [Node; 49] = [
    Node::new(0, "Hat", "Base", -1),
    Node::new(1, "string", "m_Name", -1),
    Node::new(2, "Array", "Array", -1).array().aligned(),
    Node::new(3, "int", "size", 4),
    Node::new(3, "char", "data", 1),
    Node::new(1, "bool", "worn", 1),
    Node::new(1, "SInt8", "tilt", 1),
    Node::new(1, "UInt16", "brim", 2).aligned(),
    Node::new(1, "SInt64", "made", 8),
    Node::new(1, "FileSize", "weight", 8),
    Node::new(1, "float", "height", 4),
    Node::new(1, "double", "width", 8),
    Node::new(1, "PPtr<Hat>", "under", 12),
    Node::new(2, "int", "m_FileID", 4),
    Node::new(2, "SInt64", "m_PathID", 8),
    Node::new(1, "PPtr<Hat>", "over", 12),
    Node::new(2, "int", "m_FileID", 4),
    Node::new(2, "SInt64", "m_PathID", 8),
    Node::new(1, "Vector2f", "tip", 8),
    Node::new(2, "float", "x", 4),
    Node::new(2, "float", "y", 4),
    Node::new(1, "vector", "stripes", -1),
    Node::new(2, "Array", "Array", -1).array().aligned(),
    Node::new(3, "int", "size", 4),
    Node::new(3, "short", "data", 2),
    Node::new(1, "vector", "flags", -1),
    Node::new(2, "Array", "Array", -1).array(),
    Node::new(3, "int", "size", 4),
    Node::new(3, "bool", "data", 1).aligned(),
    Node::new(1, "map", "pins", -1),
    Node::new(2, "Array", "Array", -1).array(),
    Node::new(3, "int", "size", 4),
    Node::new(3, "pair", "data", -1),
    Node::new(4, "string", "first", -1),
    Node::new(5, "Array", "Array", -1).array().aligned(),
    Node::new(6, "int", "size", 4),
    Node::new(6, "char", "data", 1),
    Node::new(4, "unsigned int", "second", 4),
    Node::new(1, "TypelessData", "felt", -1).array().aligned(),
    Node::new(2, "int", "size", 4),
    Node::new(2, "UInt8", "data", 1),
    Node::new(1, "Thread", "thread", 3).aligned(),
    Node::new(1, "Empty", "empty", 0),
    Node::new(1, "Box", "box", -1),
    Node::new(2, "vector", "lids", -1),
    Node::new(3, "Array", "Array", -1).array(),
    Node::new(4, "int", "size", 4),
    Node::new(4, "Empty", "data", 0),
    Node::new(1, "int", "last", 4),
];

/// Returns an object stored by [`OBJECT`], with `name` as its name.
pub fn object(name: &[u8]) -> Vec<u8> {
    let mut out = Out::default();
    out.bytes(name).put([1, -3i8 as u8]).put(40_000u16.to_le_bytes()).put((-5i64).to_le_bytes()).put((u64::MAX - 1).to_le_bytes());
    out.floats(&[1.5]).put((-0.25f64).to_le_bytes()).reference(0).word(1).put((-77i64).to_le_bytes()).floats(&[2.0, -4.0]);
    out.word(3).put([7i16, -8, 9].map(i16::to_le_bytes).concat()).put([0; 2]);
    out.word(2).put([1, 0, 0, 0]).put([0; 4]);
    out.array(&[("pearl", 6), ("", 7)], |out, &(first, second)| _ = out.bytes(first).word(second));
    out.bytes([9, 8, 7, 6, 5]).put([1, 2, 3, 0]).word(4).put((-1i32).to_le_bytes());
    out.0
}
