// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use urtext_cursor::Refused;
use urtext_trees::{Array, Reference, Struct, Value};

// The fields that a reader needs, by name. One that is missing, or of another type, is named by the error.
pub(crate) trait Needs<'v> {
    fn need(&self, name: &'static str) -> Result<Value<'v>, Refused>;

    // What `of` makes of a field, which gives `None` for one of another type.
    fn typed<T>(&self, name: &'static str, of: impl FnOnce(Value<'v>) -> Option<T>) -> Result<T, Refused> {
        of(self.need(name)?).ok_or(Refused::Malformed(name))
    }

    // A whole number, which must fit.
    fn whole<T: TryFrom<i64> + TryFrom<u64>>(&self, name: &'static str) -> Result<T, Refused> {
        self.typed(name, |value| match value {
            Value::Unsigned(n) => n.try_into().ok(),
            Value::Int(n) => n.try_into().ok(),
            _ => None,
        })
    }

    fn number(&self, name: &'static str) -> Result<u32, Refused> {
        self.whole(name)
    }

    fn float(&self, name: &'static str) -> Result<f32, Refused> {
        self.typed(name, |value| if let Value::Float(float) = value { Some(float) } else { None })
    }

    fn flag(&self, name: &'static str) -> Result<bool, Refused> {
        self.typed(name, |value| if let Value::Bool(flag) = value { Some(flag) } else { None })
    }

    fn text(&self, name: &'static str) -> Result<&'v str, Refused> {
        self.typed(name, |value| if let Value::Text(text) = value { Some(text) } else { None })
    }

    fn bytes(&self, name: &'static str) -> Result<&'v [u8], Refused> {
        self.typed(name, |value| if let Value::Bytes(bytes) = value { Some(bytes) } else { None })
    }

    fn part(&self, name: &'static str) -> Result<Struct<'v>, Refused> {
        self.typed(name, |value| if let Value::Struct(part) = value { Some(part) } else { None })
    }

    fn array(&self, name: &'static str) -> Result<Array<'v>, Refused> {
        self.typed(name, |value| if let Value::Array(array) = value { Some(array) } else { None })
    }

    fn reference(&self, name: &'static str) -> Result<Option<Reference>, Refused> {
        self.typed(name, |value| if let Value::Object(reference) = value { Some(reference) } else { None })
    }

    fn references(&self, name: &'static str) -> Result<Vec<Option<Reference>>, Refused> {
        let each = |value| if let Value::Object(reference) = value { Ok(reference) } else { Err(Refused::Malformed(name)) };
        self.array(name)?.iter().map(each).collect()
    }

    // The structs of an array.
    fn parts(&self, name: &'static str) -> Result<impl Iterator<Item = Result<Struct<'v>, Refused>>, Refused> {
        Ok(self.array(name)?.iter().map(move |value| if let Value::Struct(part) = value { Ok(part) } else { Err(Refused::Malformed(name)) }))
    }

    // What `read` makes of each key and value of a map, whose keys are texts.
    fn entries<T>(&self, name: &'static str, read: impl Fn(&'v str, Value<'v>) -> Option<T>) -> Result<Vec<T>, Refused> {
        let pairs = self.array(name)?;
        // Not for as many as it states: each can be of one byte in the file, and far larger here.
        let mut all = Vec::new();
        for pair in pairs {
            let Value::Struct(pair) = pair else { return Err(Refused::Malformed(name)) };
            let mut pair = pair.fields();
            let (Some((_, Value::Text(key))), Some((_, value))) = (pair.next(), pair.next()) else { return Err(Refused::Malformed(name)) };
            all.push(read(key, value).ok_or(Refused::Malformed(name))?);
        }
        Ok(all)
    }

    fn vector<const N: usize>(&self, name: &'static str, of: [&str; N]) -> Result<[f32; N], Refused> {
        self.typed(name, |value| vector(value, of))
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

// All fields of a struct, found in one pass. `Struct::get` passes over those before the one it is asked for, which takes a
// while if several long maps lie behind each other.
pub(crate) struct Found<'v>(Vec<(&'v str, Value<'v>)>);

impl<'v> Found<'v> {
    pub(crate) fn of(from: &Struct<'v>) -> Found<'v> {
        Found(from.fields().collect())
    }

    pub(crate) fn has(&self, name: &str) -> bool {
        self.0.iter().any(|field| field.0 == name)
    }
}

impl<'v> Needs<'v> for Found<'v> {
    fn need(&self, name: &'static str) -> Result<Value<'v>, Refused> {
        self.0.iter().find(|field| field.0 == name).map(|field| field.1).ok_or(Refused::Malformed(name))
    }
}

// The numbers of a struct that has these alone.
pub(crate) fn vector<const N: usize>(value: Value, of: [&str; N]) -> Option<[f32; N]> {
    let Value::Struct(value) = value else { return None };
    let (mut all, mut fields) = ([0.0; N], value.fields());
    for (number, wanted) in all.iter_mut().zip(of) {
        let Some((name, Value::Float(value))) = fields.next() else { return None };
        *number = value;
        if name != wanted {
            return None;
        }
    }
    fields.next().is_none().then_some(all)
}

// Names the field `owner` for whatever is malformed in it, as the name of its own field, such as `size`, says too little.
pub(crate) fn within<T>(owner: &'static str, read: Result<T, Refused>) -> Result<T, Refused> {
    read.map_err(|why| if let Refused::Malformed(_) = why { Refused::Malformed(owner) } else { why })
}

pub(crate) fn floats<const N: usize>(bytes: &[u8]) -> [f32; N] {
    let words = bytes.as_chunks().0;
    std::array::from_fn(|n| f32::from_le_bytes(words[n]))
}
