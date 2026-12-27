// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use urtext_cursor::Refused;

use super::Tree;

const MANAGED: [&str; 2] = ["ManagedReferencesRegistry", "ReferencedObjectData"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Shape {
    Bool,
    Signed,
    Unsigned,
    Float,
    Reference,
    // A count, then that many elements.
    Array,
    // A count, then that many bytes.
    Bytes,
    Text,
    // A type around an array and nothing else, as `vector` and `map` are.
    Around,
    Struct,
    Unread,
    // An object of a type that the file names beside it, stored where the field is.
    Managed,
}

// Both are right only once the nodes in `n` have their shapes.
impl Tree {
    pub(super) fn array(&self, n: usize) -> Result<Shape, Refused> {
        let mut fields = self.fields(n).map(|field| &self.nodes[field]);
        let (Some(count), Some(of), None) = (fields.next(), fields.next(), fields.next()) else { return Err(Refused::Malformed("an array in a type tree")) };
        if !matches!((count.shape, count.size, count.aligned), (Shape::Signed | Shape::Unsigned, Some(4), false)) {
            return Err(Refused::Malformed("an array's count in a type tree"));
        }
        let bytes = matches!((of.shape, of.size, of.aligned), (Shape::Signed | Shape::Unsigned, Some(1), false));
        Ok(if bytes { Shape::Bytes } else { Shape::Array })
    }

    // Returns the shape and the size of a node that is no array and states the size `stated`.
    pub(super) fn shaped(&self, n: usize, stated: Option<u32>) -> (Shape, Option<u32>) {
        let (of, mut fields) = (self.type_of(n), self.fields(n));
        let (first, more) = (fields.next(), fields.next().is_some());
        match (first, stated) {
            _ if MANAGED.contains(&of) => (Shape::Managed, None),
            (None, None) => (Shape::Managed, None),
            (None, Some(size)) => (plain(of, size), stated),
            (Some(array), _) if !more && self.name_of(array) == "Array" && matches!(self.nodes[array].shape, Shape::Array | Shape::Bytes) => {
                (if of == "string" && self.nodes[array].shape == Shape::Bytes { Shape::Text } else { Shape::Around }, None)
            }
            (Some(first), _) => {
                // A field of no bytes is counted as it is passed over, so a struct with one is not passed over at once.
                let size = self.fields(n).try_fold(0u32, |size, field| size.checked_add(self.packed(field).filter(|&size| size > 0)? as u32));
                let refers = of.starts_with("PPtr<") && size == Some(12) && self.nodes[first].size == Some(4);
                (if refers { Shape::Reference } else { Shape::Struct }, size)
            }
        }
    }
}

fn plain(of: &str, size: u32) -> Shape {
    match (of, size) {
        (_, 0) => Shape::Struct,
        ("bool", 1) => Shape::Bool,
        ("SInt8", 1) | ("SInt16" | "short", 2) | ("SInt32" | "int", 4) | ("SInt64" | "long long", 8) => Shape::Signed,
        ("UInt8" | "char", 1) | ("UInt16" | "unsigned short", 2) => Shape::Unsigned,
        ("UInt32" | "unsigned int" | "Type*", 4) | ("UInt64" | "unsigned long long" | "FileSize", 8) => Shape::Unsigned,
        ("float", 4) | ("double", 8) => Shape::Float,
        _ => Shape::Unread,
    }
}
