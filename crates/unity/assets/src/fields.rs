// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use urtext_cursor::Refused;
use urtext_trees::{Array, Reference, Struct, Value};

// The fields that a reader needs, by name. One that is missing, or of another type, is named by the error.
pub(crate) trait Needs<'v> {
    fn need(&self, name: &'static str) -> Result<Value<'v>, Refused>;

    fn number(&self, name: &'static str) -> Result<u32, Refused> {
        match self.need(name)? {
            Value::Unsigned(n) => n.try_into().ok(),
            Value::Int(n) => n.try_into().ok(),
            _ => None,
        }
        .ok_or(Refused::Malformed(name))
    }

    fn flag(&self, name: &'static str) -> Result<bool, Refused> {
        match self.need(name)? {
            Value::Bool(flag) => Ok(flag),
            _ => Err(Refused::Malformed(name)),
        }
    }

    fn text(&self, name: &'static str) -> Result<&'v str, Refused> {
        match self.need(name)? {
            Value::Text(text) => Ok(text),
            _ => Err(Refused::Malformed(name)),
        }
    }

    fn bytes(&self, name: &'static str) -> Result<&'v [u8], Refused> {
        match self.need(name)? {
            Value::Bytes(bytes) => Ok(bytes),
            _ => Err(Refused::Malformed(name)),
        }
    }

    fn part(&self, name: &'static str) -> Result<Struct<'v>, Refused> {
        match self.need(name)? {
            Value::Struct(part) => Ok(part),
            _ => Err(Refused::Malformed(name)),
        }
    }

    fn array(&self, name: &'static str) -> Result<Array<'v>, Refused> {
        match self.need(name)? {
            Value::Array(array) => Ok(array),
            _ => Err(Refused::Malformed(name)),
        }
    }

    fn reference(&self, name: &'static str) -> Result<Option<Reference>, Refused> {
        match self.need(name)? {
            Value::Object(reference) => Ok(reference),
            _ => Err(Refused::Malformed(name)),
        }
    }

    fn references(&self, name: &'static str) -> Result<Vec<Option<Reference>>, Refused> {
        let each = |value| if let Value::Object(reference) = value { Ok(reference) } else { Err(Refused::Malformed(name)) };
        self.array(name)?.iter().map(each).collect()
    }

    // The structs of an array.
    fn parts(&self, name: &'static str) -> Result<impl Iterator<Item = Result<Struct<'v>, Refused>>, Refused> {
        Ok(self.array(name)?.iter().map(move |value| if let Value::Struct(part) = value { Ok(part) } else { Err(Refused::Malformed(name)) }))
    }

    // The elements of an array that are each stored in `N` bytes.
    fn packed<const N: usize>(&self, name: &'static str) -> Result<&'v [[u8; N]], Refused> {
        let array = self.array(name)?;
        let elements = array.packed().unwrap_or_default().as_chunks().0;
        let whole = array.packed().is_some_and(|bytes| Some(bytes.len()) == array.len().checked_mul(N));
        if whole { Ok(elements) } else { Err(Refused::Malformed(name)) }
    }
}

impl<'v> Needs<'v> for Struct<'v> {
    fn need(&self, name: &'static str) -> Result<Value<'v>, Refused> {
        self.get(name).ok_or(Refused::Malformed(name))
    }
}

// Names the field `owner` for whatever is malformed in it, as the name of its own field, such as `size`, says too little.
pub(crate) fn within<T>(owner: &'static str, read: Result<T, Refused>) -> Result<T, Refused> {
    read.map_err(|why| if let Refused::Malformed(_) = why { Refused::Malformed(owner) } else { why })
}

pub(crate) fn floats<const N: usize>(bytes: &[u8]) -> [f32; N] {
    let words = bytes.as_chunks().0;
    std::array::from_fn(|n| f32::from_le_bytes(words[n]))
}
