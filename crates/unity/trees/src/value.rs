// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt;

use urtext_cursor::{Cursor, Refused};

use crate::tree::{Shape, Tree};
use crate::walk::EMPTY;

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

/// The fields of an object, or of a struct in it.
#[derive(Clone, Copy)]
pub struct Struct<'v> {
    from: Place<'v>,
    node: usize,
}

/// The elements of an array.
#[derive(Clone, Copy)]
pub struct Array<'v> {
    from: Place<'v>,
    element: usize,
    count: usize,
}

/// The fields of a [`Struct`] in the order they are stored, each with its name.
#[derive(Clone)]
pub struct Fields<'v> {
    within: Struct<'v>,
    next: Place<'v>,
    field: Option<usize>,
}

/// The elements of an [`Array`] in order.
#[derive(Clone)]
pub struct Items<'v> {
    array: Array<'v>,
    next: Place<'v>,
    left: usize,
}

impl fmt::Debug for Struct<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Struct").field("type", &self.type_name()).finish_non_exhaustive()
    }
}

impl fmt::Debug for Array<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Array").field("type", &self.type_name()).field("len", &self.count).finish_non_exhaustive()
    }
}

impl fmt::Debug for Fields<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Fields").field("within", &self.within).finish_non_exhaustive()
    }
}

impl fmt::Debug for Items<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Items").field("array", &self.array).field("left", &self.left).finish_non_exhaustive()
    }
}

impl<'v> Struct<'v> {
    /// The name of the struct's type (`Vector3f`), or of the object's class.
    pub fn type_name(&self) -> &'v str {
        self.from.tree.type_of(self.node)
    }

    /// The version of the struct's type, which the engine raises when it stores the same fields in another way.
    pub fn version(&self) -> u16 {
        self.from.tree.version_of(self.node)
    }

    /// Returns the value of the field named `name`. It passes over the fields before it, so read many fields of a large
    /// object by [`Struct::fields`].
    pub fn get(&self, name: &str) -> Option<Value<'v>> {
        let Place { tree, .. } = self.from;
        let mut at = self.from;
        for field in tree.fields(self.node) {
            if tree.name_of(field) == name {
                return at.value(field);
            }
            at.pass(field)?;
        }
        None
    }

    /// Returns every field with its name.
    pub fn fields(&self) -> Fields<'v> {
        Fields { within: *self, next: self.from, field: self.from.tree.next_field(self.node, None) }
    }
}

impl<'v> Iterator for Fields<'v> {
    type Item = (&'v str, Value<'v>);

    fn next(&mut self) -> Option<Self::Item> {
        let (field, tree) = (self.field?, self.next.tree);
        let value = self.next.value(field)?;
        self.next.pass(field)?;
        self.field = tree.next_field(self.within.node, Some(field));
        Some((tree.name_of(field), value))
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
    pub fn type_name(&self) -> &'v str {
        self.from.tree.type_of(self.element)
    }

    /// Returns the elements in order.
    pub fn iter(&self) -> Items<'v> {
        Items { array: *self, next: self.from, left: self.count }
    }

    /// Returns the elements' bytes, if every element is stored in the same number of bytes. The numbers in them are
    /// little-endian and one after another. This is much faster than [`Array::iter`] for a long array.
    pub fn packed(&self) -> Option<&'v [u8]> {
        let Place { tree, bytes, at } = self.from;
        bytes.get(at..)?.get(..self.count.checked_mul(tree.packed(self.element)?)?)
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
        self.left = self.left.checked_sub(1)?;
        let value = self.next.value(self.array.element)?;
        self.next.pass(self.array.element)?;
        Some(value)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        (self.left, Some(self.left))
    }
}

impl ExactSizeIterator for Items<'_> {}

impl Tree {
    /// Reads an object from the whole of its bytes, which are checked against the tree from first to last here, so that
    /// its values can be read without an error later. Fails with [`Refused::Malformed`] if the object is longer than
    /// the tree says.
    pub fn object<'v>(&'v self, bytes: &'v [u8]) -> Result<Struct<'v>, Refused> {
        self.check(bytes)?;
        Ok(Struct { from: Place { tree: self, bytes, at: 0 }, node: 0 })
    }

    /// Returns the name an object states, from only the first of its bytes, as it lies near the start and a mesh is large.
    /// Returns `None` if the objects [state none](Tree::is_named), or if it is not UTF-8.
    ///
    /// Fails with [`Refused::Short`] if the name does not end in `first`. Unlike [`Tree::object`], this checks nothing after
    /// the name.
    pub fn name_in<'v>(&self, first: &'v [u8]) -> Result<Option<&'v str>, Refused> {
        let Some(named) = self.named() else { return Ok(None) };
        let (mut c, mut empty) = (Cursor::new(first), first.len() + EMPTY);
        self.fields(0).take_while(|&field| field != named).try_for_each(|field| self.pass(field, &mut c, &mut empty))?;
        let count = c.u32()? as usize;
        Ok(std::str::from_utf8(c.take(count)?).ok())
    }
}

// An offset in an object whose bytes were checked against its tree. Reading there gives `None` only without that check.
#[derive(Clone, Copy)]
struct Place<'v> {
    tree: &'v Tree,
    bytes: &'v [u8],
    at: usize,
}

impl<'v> Place<'v> {
    fn cursor(&self) -> Option<Cursor<'v>> {
        let mut c = Cursor::new(self.bytes);
        c.seek(self.at).ok()?;
        Some(c)
    }

    // Moves past the value of `node` that lies here. Most are of one size, which is quicker to add than to read by.
    fn pass(&mut self, node: usize) -> Option<()> {
        if let Some(size) = self.tree.packed(node) {
            self.at += size;
            return Some(());
        }
        let mut c = self.cursor()?;
        self.tree.pass(node, &mut c, &mut { usize::MAX }).ok()?;
        self.at = c.at();
        Some(())
    }

    // Returns the value of `node` that lies here.
    fn value(&self, node: usize) -> Option<Value<'v>> {
        let (mut c, held) = (self.cursor()?, self.tree.node(node));
        Some(match (held.shape, held.size) {
            (Shape::Bool, _) => Value::Bool(c.u8().ok()? != 0),
            (Shape::Signed, Some(1)) => Value::Int((c.u8().ok()? as i8).into()),
            (Shape::Signed, Some(2)) => Value::Int(c.i16().ok()?.into()),
            (Shape::Signed, Some(4)) => Value::Int(c.i32().ok()?.into()),
            (Shape::Signed, _) => Value::Int(c.i64().ok()?),
            (Shape::Unsigned, Some(1)) => Value::Unsigned(c.u8().ok()?.into()),
            (Shape::Unsigned, Some(2)) => Value::Unsigned(c.u16().ok()?.into()),
            (Shape::Unsigned, Some(4)) => Value::Unsigned(c.u32().ok()?.into()),
            (Shape::Unsigned, _) => Value::Unsigned(c.u64().ok()?),
            (Shape::Float, Some(4)) => Value::Float(c.f32().ok()?),
            (Shape::Float, _) => Value::Double(f64::from_bits(c.u64().ok()?)),
            (Shape::Reference, _) => {
                let to = Reference { file: c.i32().ok()?, id: c.i64().ok()? };
                Value::Object(Some(to).filter(|to| to.id != 0))
            }
            (Shape::Bytes, _) => {
                let count = c.u32().ok()? as usize;
                Value::Bytes(c.take(count).ok()?)
            }
            (Shape::Text, _) => {
                let count = c.u32().ok()? as usize;
                let bytes = c.take(count).ok()?;
                std::str::from_utf8(bytes).map_or(Value::Bytes(bytes), Value::Text)
            }
            (Shape::Around, _) => return self.value(self.tree.inner(node)),
            (Shape::Array, _) => {
                let count = c.u32().ok()? as usize;
                Value::Array(Array { from: Place { at: c.at(), ..*self }, element: self.tree.element(node), count })
            }
            (Shape::Struct, _) => Value::Struct(Struct { from: *self, node }),
            (Shape::Unread | Shape::Managed, _) => Value::Unread(self.tree.type_of(node)),
        })
    }
}
