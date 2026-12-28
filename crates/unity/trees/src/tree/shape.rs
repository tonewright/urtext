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
                // The number of a file in four bytes, then that of an object in eight.
                let refers = of.starts_with("PPtr<") && size == Some(12) && self.nodes[first].size == Some(4);
                (if refers { Shape::Reference } else { Shape::Struct }, size)
            }
        }
    }
}

// The types that hold no fields, each with its size.
const PLAIN: [(&str, u32, Shape); 20] = [
    ("bool", 1, Shape::Bool),
    ("char", 1, Shape::Unsigned),
    ("SInt8", 1, Shape::Signed),
    ("UInt8", 1, Shape::Unsigned),
    ("short", 2, Shape::Signed),
    ("SInt16", 2, Shape::Signed),
    ("UInt16", 2, Shape::Unsigned),
    ("unsigned short", 2, Shape::Unsigned),
    ("int", 4, Shape::Signed),
    ("SInt32", 4, Shape::Signed),
    ("UInt32", 4, Shape::Unsigned),
    ("unsigned int", 4, Shape::Unsigned),
    ("Type*", 4, Shape::Unsigned),
    ("float", 4, Shape::Float),
    ("long long", 8, Shape::Signed),
    ("SInt64", 8, Shape::Signed),
    ("UInt64", 8, Shape::Unsigned),
    ("unsigned long long", 8, Shape::Unsigned),
    ("FileSize", 8, Shape::Unsigned),
    ("double", 8, Shape::Float),
];

fn plain(of: &str, size: u32) -> Shape {
    if size == 0 {
        return Shape::Struct;
    }
    PLAIN.iter().find(|plain| (plain.0, plain.1) == (of, size)).map_or(Shape::Unread, |plain| plain.2)
}

// Returns the size of the type `of`, if it is one that holds no fields.
pub(crate) fn plain_size(of: &str) -> Option<i32> {
    PLAIN.iter().find(|plain| plain.0 == of).map(|plain| plain.1 as i32)
}
