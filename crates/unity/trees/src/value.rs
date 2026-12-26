// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt;

use urtext_cursor::Cursor;

use crate::tree::Shape;
use crate::Tree;

/// The value of a field. It borrows from the object's bytes and its tree, and a struct or an array is read as its
/// fields or elements are asked for.
#[derive(Clone, Copy, Debug)]
#[non_exhaustive]
pub enum Value<'v> {
    /// A boolean.
    Bool(bool),
    /// A signed integer of any size, and the value of an enumeration.
    Int(i64),
    /// An unsigned integer of any size.
    Unsigned(u64),
    /// A float of four bytes.
    Float(f32),
    /// A float of eight bytes.
    Double(f64),
    /// A string.
    Text(&'v str),
    /// An array of bytes, or a string that is not UTF-8: a `TextAsset` holds any file so.
    Bytes(&'v [u8]),
    /// A reference to an object, or `None` if it refers to none.
    Object(Option<Reference>),
    /// A struct, with its fields.
    Struct(Struct<'v>),
    /// An array, a list or a set. The elements of a map are structs of `first`, the key, and `second`.
    Array(Array<'v>),
    /// A value that this reader does not read, by the name of its type.
    Unread(&'v str),
}

/// A reference to an object of the same file or another.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Reference {
    /// The file: 0 for the one that holds the reference, or the number of one of its external files, from 1.
    pub file: i32,
    /// The object's number in that file.
    pub id: i64,
}

/// The fields of an object or of a struct in it.
#[derive(Clone, Copy)]
pub struct Struct<'v> {
    pub(crate) tree: &'v Tree,
    pub(crate) bytes: &'v [u8],
    pub(crate) node: usize,
    pub(crate) at: usize,
}

/// The elements of an array.
#[derive(Clone, Copy)]
pub struct Array<'v> {
    tree: &'v Tree,
    bytes: &'v [u8],
    of: usize,
    at: usize,
    count: usize,
}

/// The fields of a [`Struct`] in the order they are stored, each with its name.
#[derive(Clone)]
pub struct Fields<'v> {
    of: Struct<'v>,
    next: usize,
    c: Cursor<'v>,
}

/// The elements of an [`Array`] in order.
#[derive(Clone)]
pub struct Items<'v> {
    of: Array<'v>,
    left: usize,
    c: Cursor<'v>,
}

impl fmt::Debug for Struct<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Struct").field("kind", &self.kind()).finish_non_exhaustive()
    }
}

impl fmt::Debug for Array<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Array").field("kind", &self.kind()).field("len", &self.count).finish_non_exhaustive()
    }
}

impl fmt::Debug for Fields<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Fields").field("of", &self.of).finish_non_exhaustive()
    }
}

impl fmt::Debug for Items<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Items").field("of", &self.of).field("left", &self.left).finish_non_exhaustive()
    }
}

impl<'v> Struct<'v> {
    /// The name of the struct's type (`Vector3f`), or of the object's class.
    pub fn kind(&self) -> &'v str {
        self.tree.kind_of(self.node)
    }

    /// Returns the value of the field named `name`. It passes over the fields before it, so read many fields of a large
    /// object by [`Struct::fields`].
    pub fn get(&self, name: &str) -> Option<Value<'v>> {
        let mut c = cursor(self.bytes, self.at)?;
        for field in self.tree.fields(self.node) {
            if self.tree.name_of(field) == name {
                return value(self.tree, self.bytes, field, c.at());
            }
            self.tree.pass(field, &mut c, &mut { usize::MAX }).ok()?;
        }
        None
    }

    /// Returns every field with its name.
    pub fn fields(&self) -> Fields<'v> {
        Fields { of: *self, next: self.node + 1, c: cursor(self.bytes, self.at).unwrap_or_else(|| Cursor::new(&[])) }
    }
}

impl<'v> Iterator for Fields<'v> {
    type Item = (&'v str, Value<'v>);

    fn next(&mut self) -> Option<Self::Item> {
        let Struct { tree, bytes, node, .. } = self.of;
        let field = Some(self.next).filter(|&next| next < tree.nodes[node].end as usize)?;
        let held = value(tree, bytes, field, self.c.at())?;
        tree.pass(field, &mut self.c, &mut { usize::MAX }).ok()?;
        self.next = tree.nodes[field].end as usize;
        Some((tree.name_of(field), held))
    }
}

impl<'v> Array<'v> {
    /// The number of elements.
    pub fn len(&self) -> usize {
        self.count
    }

    /// Whether there are no elements.
    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    /// The name of the elements' type (`float`, `Vector3f`).
    pub fn kind(&self) -> &'v str {
        self.tree.kind_of(self.of)
    }

    /// Returns the elements in order.
    pub fn iter(&self) -> Items<'v> {
        Items { of: *self, left: self.count, c: cursor(self.bytes, self.at).unwrap_or_else(|| Cursor::new(&[])) }
    }

    /// Returns the elements' bytes, if every element is stored in the same number of bytes. The numbers in them are
    /// little-endian and one after another. This is much faster than [`Array::iter`] for a long array.
    pub fn packed(&self) -> Option<&'v [u8]> {
        let size = self.tree.packed(self.of)?;
        self.bytes.get(self.at..)?.get(..self.count.checked_mul(size)?)
    }
}

impl<'v> IntoIterator for Array<'v> {
    type Item = Value<'v>;
    type IntoIter = Items<'v>;

    fn into_iter(self) -> Items<'v> {
        self.iter()
    }
}

impl<'v> Iterator for Items<'v> {
    type Item = Value<'v>;

    fn next(&mut self) -> Option<Value<'v>> {
        let Array { tree, bytes, of, .. } = self.of;
        self.left = self.left.checked_sub(1)?;
        let held = value(tree, bytes, of, self.c.at())?;
        tree.pass(of, &mut self.c, &mut { usize::MAX }).ok()?;
        Some(held)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        (self.left, Some(self.left))
    }
}

impl ExactSizeIterator for Items<'_> {}

fn cursor(bytes: &[u8], at: usize) -> Option<Cursor<'_>> {
    let mut c = Cursor::new(bytes);
    c.seek(at).ok()?;
    Some(c)
}

// `None` only if the bytes were not checked against the tree.
fn value<'v>(tree: &'v Tree, bytes: &'v [u8], node: usize, at: usize) -> Option<Value<'v>> {
    let mut c = cursor(bytes, at)?;
    let held = &tree.nodes[node];
    Some(match (held.shape, held.size) {
        (Shape::Bool, _) => Value::Bool(c.u8().ok()? != 0),
        (Shape::Signed, Some(size)) => Value::Int(match size {
            1 => i64::from(c.u8().ok()? as i8),
            2 => c.i16().ok()?.into(),
            4 => c.i32().ok()?.into(),
            _ => c.i64().ok()?,
        }),
        (Shape::Unsigned, Some(size)) => Value::Unsigned(match size {
            1 => c.u8().ok()?.into(),
            2 => c.u16().ok()?.into(),
            4 => c.u32().ok()?.into(),
            _ => c.u64().ok()?,
        }),
        (Shape::Float, Some(4)) => Value::Float(c.f32().ok()?),
        (Shape::Float, _) => Value::Double(f64::from_bits(c.u64().ok()?)),
        (Shape::Reference, _) => {
            let to = Reference { file: c.i32().ok()?, id: c.i64().ok()? };
            Value::Object(Some(to).filter(|to| to.id != 0))
        }
        (Shape::Bytes | Shape::Text, _) => {
            let count = c.u32().ok()? as usize;
            let bytes = c.take(count).ok()?;
            match std::str::from_utf8(bytes) {
                Ok(text) if held.shape == Shape::Text => Value::Text(text),
                _ => Value::Bytes(bytes),
            }
        }
        (Shape::Around, _) => return value(tree, bytes, node + 1, at),
        (Shape::Array, _) => {
            let count = c.u32().ok()? as usize;
            Value::Array(Array { tree, bytes, of: node + 2, at: c.at(), count })
        }
        (Shape::Struct, _) => Value::Struct(Struct { tree, bytes, node, at }),
        _ => Value::Unread(tree.kind_of(node)),
    })
}
