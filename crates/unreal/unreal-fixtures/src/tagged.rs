// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::package::numbered;
use crate::W;

/// Writes tagged properties, with names from the name map given.
pub struct Tagged<'a>(pub &'a [&'a str]);

impl Tagged<'_> {
    /// Writes `name` as [`numbered`](crate::numbered) does.
    pub fn name(&self, w: &mut W, name: &str) {
        numbered(w, self.0, name);
    }

    /// Writes the tag of a property of type `kind` whose value takes `size` bytes. `inner` is the type it holds, if it
    /// states one.
    pub fn head(&self, w: &mut W, name: &str, kind: &str, size: usize, inner: Option<&str>) {
        self.name(w, name);
        self.name(w, kind);
        w.i32(size as i32).i32(0);
        if let Some(inner) = inner {
            self.name(w, inner);
        }
        w.u8(0);
    }

    /// Writes a boolean property.
    pub fn boolean(&self, w: &mut W, name: &str, value: bool) {
        self.name(w, name);
        self.name(w, "BoolProperty");
        w.i32(0).i32(0).u8(value as u8).u8(0);
    }

    /// Writes a struct property of type `inner`, whose bytes are `value`.
    pub fn structure(&self, w: &mut W, name: &str, inner: &str, value: &[u8]) {
        self.struct_tag(w, name, inner, value.len());
        w.u8(0).0.extend(value);
    }

    /// Writes a struct property as [`Tagged::structure`] does, with a property GUID in its tag, all zeros.
    pub fn structure_with_guid(&self, w: &mut W, name: &str, inner: &str, value: &[u8]) {
        self.struct_tag(w, name, inner, value.len());
        w.u8(1).zeros(16).0.extend(value);
    }

    fn struct_tag(&self, w: &mut W, name: &str, inner: &str, size: usize) {
        self.name(w, name);
        self.name(w, "StructProperty");
        w.i32(size as i32).i32(0);
        self.name(w, inner);
        w.zeros(16);
    }

    /// Writes an array property of `count` elements of type `inner`, whose bytes are `elements`.
    pub fn array(&self, w: &mut W, name: &str, inner: &str, count: usize, elements: &[u8]) {
        self.head(w, name, "ArrayProperty", elements.len() + 4, Some(inner));
        w.i32(count as i32).0.extend(elements);
    }

    /// Writes an array property of `count` structs of type `inner`, whose bytes are `elements`.
    pub fn structures(&self, w: &mut W, name: &str, inner: &str, count: usize, elements: &[u8]) {
        let mut listed = W::default();
        self.structure(&mut listed, name, inner, elements);
        self.array(w, name, "StructProperty", count, &listed.0);
    }
}
