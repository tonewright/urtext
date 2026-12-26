// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use urtext_cursor::{Cursor, Refused};

use crate::tree::Shape;
use crate::{Struct, Tree};

// The empty values that an object of any size may hold.
const EMPTY: usize = 1024;

impl Tree {
    /// Reads an object from the whole of its bytes, which are checked against the tree from first to last here, so that
    /// its values can be read without an error later. Fails with [`Refused::Malformed`] if the object is longer than
    /// the tree says.
    pub fn object<'v>(&'v self, bytes: &'v [u8]) -> Result<Struct<'v>, Refused> {
        let (mut c, mut empty) = (Cursor::new(bytes), bytes.len() + self.nodes.len() + EMPTY);
        self.pass(0, &mut c, &mut empty)?;
        if c.left() > 0 {
            return Err(Refused::Malformed("an object's length"));
        }
        Ok(Struct { tree: self, bytes, node: 0, at: 0 })
    }

    // Passes over the value of `node`. `empty` is the number of values without a byte that may still be passed: the bytes
    // of an object bound the others.
    pub(crate) fn pass(&self, node: usize, c: &mut Cursor, empty: &mut usize) -> Result<(), Refused> {
        let held = &self.nodes[node];
        if let Some(size @ 1..) = held.size {
            c.skip(size as usize)?;
            return if held.aligned { c.align(4) } else { Ok(()) };
        }
        let before = c.at();
        match held.shape {
            Shape::Bytes => {
                let count = c.u32()? as usize;
                c.skip(count)?;
            }
            Shape::Array => self.pass_elements(node + 2, c, empty)?,
            Shape::Managed => return Err(Refused::unsupported("an object with managed references")),
            _ => self.fields(node).try_for_each(|field| self.pass(field, c, empty))?,
        }
        if held.aligned {
            c.align(4)?;
        }
        if c.at() == before {
            *empty = empty.checked_sub(1).ok_or(Refused::Malformed("the number of empty values"))?;
        }
        Ok(())
    }

    fn pass_elements(&self, of: usize, c: &mut Cursor, empty: &mut usize) -> Result<(), Refused> {
        let count = c.u32()? as usize;
        if let Some(size) = self.packed(of).filter(|&size| size > 0) {
            return c.skip(count.checked_mul(size).ok_or(Refused::Short)?);
        }
        (0..count).try_for_each(|_| self.pass(of, c, empty))
    }

    // The distance from one element to the next, if it is always the same.
    pub(crate) fn packed(&self, of: usize) -> Option<usize> {
        let held = &self.nodes[of];
        held.size.filter(|_| !held.aligned).map(|size| size as usize)
    }
}
