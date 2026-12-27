// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use urtext_cursor::{Cursor, Refused};

use crate::tree::{Shape, Tree};

// The empty values that an object of any size may hold.
const EMPTY: usize = 1024;

impl Tree {
    // Checks an object from its first byte to its last.
    pub(crate) fn check(&self, bytes: &[u8]) -> Result<(), Refused> {
        let mut c = Cursor::new(bytes);
        self.pass(0, &mut c, &mut self.most_empty(bytes))?;
        if c.left() > 0 { Err(Refused::Malformed("an object's length")) } else { Ok(()) }
    }

    // The number of values without a byte that an object may hold. Its bytes bound the others.
    pub(crate) fn most_empty(&self, bytes: &[u8]) -> usize {
        bytes.len() + self.len() + EMPTY
    }

    // Passes over the value of `node`. `empty` is the number of values without a byte that may still be passed.
    pub(crate) fn pass(&self, node: usize, c: &mut Cursor, empty: &mut usize) -> Result<(), Refused> {
        let held = self.node(node);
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
            Shape::Array => self.pass_elements(self.element(node), c, empty)?,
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

    fn pass_elements(&self, element: usize, c: &mut Cursor, empty: &mut usize) -> Result<(), Refused> {
        let count = c.u32()? as usize;
        if let Some(size) = self.packed(element).filter(|&size| size > 0) {
            return c.skip(count.checked_mul(size).ok_or(Refused::Short)?);
        }
        (0..count).try_for_each(|_| self.pass(element, c, empty))
    }
}
