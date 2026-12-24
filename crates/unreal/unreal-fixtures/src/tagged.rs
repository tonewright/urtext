// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::package::numbered;
use crate::W;

/// Writes tagged properties, each name an entry of the name map given.
pub struct Tagged<'a>(pub &'a [&'a str]);

impl Tagged<'_> {
    /// Writes `name`, a name ending `_<n>` as its stem numbered `n + 1`.
    pub fn name(&self, w: &mut W, name: &str) {
        numbered(w, self.0, name);
    }

    /// Writes the tag of the property `name`, of the kind `kind` and `size` bytes, `inner` the kind it holds.
    pub fn head(&self, w: &mut W, name: &str, kind: &str, size: usize, inner: Option<&str>) {
        self.name(w, name);
        self.name(w, kind);
        w.i32(size as i32).i32(0);
        if let Some(inner) = inner {
            self.name(w, inner);
        }
        w.u8(0);
    }

    /// Writes the boolean `name`.
    pub fn boolean(&self, w: &mut W, name: &str, value: bool) {
        self.name(w, name);
        self.name(w, "BoolProperty");
        w.i32(0).i32(0).u8(value as u8).u8(0);
    }

    /// Writes the struct `name`, of the type `inner`, holding `value`.
    pub fn structure(&self, w: &mut W, name: &str, inner: &str, value: &[u8]) {
        self.name(w, name);
        self.name(w, "StructProperty");
        w.i32(value.len() as i32).i32(0);
        self.name(w, inner);
        w.zeros(16).u8(0);
        w.0.extend(value);
    }

    /// Writes the array `name` of `count` elements of the kind `inner`, `elements` their bytes.
    pub fn array(&self, w: &mut W, name: &str, inner: &str, count: usize, elements: &[u8]) {
        self.head(w, name, "ArrayProperty", elements.len() + 4, Some(inner));
        w.i32(count as i32).0.extend(elements);
    }

    /// Writes the array `name` of `count` structs of the type `inner`, `elements` their properties.
    pub fn structures(&self, w: &mut W, name: &str, inner: &str, count: usize, elements: &[u8]) {
        let mut listed = W::default();
        self.structure(&mut listed, name, inner, elements);
        self.array(w, name, "StructProperty", count, &listed.0);
    }
}
