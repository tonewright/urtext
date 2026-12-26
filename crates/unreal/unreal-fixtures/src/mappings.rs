// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::{Packing, W};

/// The type of a property in a mappings file (`.usmap`).
#[derive(Clone, Copy)]
pub enum Typed {
    /// A type without parameters, by its number in the file (2 for `IntProperty`).
    Plain(u8),
    /// A struct, by its name.
    Struct(&'static str),
    /// An enumeration, by its stored type and its name.
    Enum(&'static Typed, &'static str),
    /// An array.
    Array(&'static Typed),
    /// A set.
    Set(&'static Typed),
    /// An optional value.
    Optional(&'static Typed),
    /// A map, by its key and value types.
    Map(&'static Typed, &'static Typed),
}

/// A property of a struct: its index, its array size, its name and its type.
pub type Slot = (u16, u8, &'static str, Typed);

/// A mappings file (`.usmap`).
#[derive(Clone)]
pub struct Usmap {
    /// The version of the file, 0 to 5.
    pub format: u8,
    /// The codec, if any. The format has a number for Oodle and Zstandard; any other is written as 9, which stands for
    /// none.
    pub packing: Option<Packing>,
    /// The file versions of Unreal 4 and of Unreal 5, if stated. Needs version 1 or later.
    pub stated: Option<(i32, i32)>,
    /// The enumerations, each with its values.
    pub enums: Vec<(&'static str, Vec<(i64, &'static str)>)>,
    /// The structs: the name, the parent's name, the number of property indices and the properties.
    pub structs: Vec<(&'static str, Option<&'static str>, u16, Vec<Slot>)>,
}

impl Default for Usmap {
    fn default() -> Self {
        Usmap { format: 5, packing: None, stated: None, enums: Vec::new(), structs: Vec::new() }
    }
}

#[derive(Default)]
struct Names(Vec<&'static str>);

impl Names {
    fn of(&mut self, name: &'static str) -> u32 {
        self.0.iter().position(|held| *held == name).unwrap_or_else(|| {
            self.0.push(name);
            self.0.len() - 1
        }) as u32
    }

    fn typed(&mut self, w: &mut W, typed: Typed) {
        match typed {
            Typed::Plain(n) => _ = w.u8(n),
            Typed::Struct(name) => _ = w.u8(9).u32(self.of(name)),
            Typed::Enum(under, name) => {
                self.typed(w.u8(26), *under);
                w.u32(self.of(name));
            }
            Typed::Array(of) => self.typed(w.u8(8), *of),
            Typed::Set(of) => self.typed(w.u8(25), *of),
            Typed::Optional(of) => self.typed(w.u8(28), *of),
            Typed::Map(key, value) => {
                self.typed(w.u8(24), *key);
                self.typed(w, *value);
            }
        }
    }
}

impl Usmap {
    /// Returns the file's bytes.
    pub fn bytes(&self) -> Vec<u8> {
        let (mut names, mut body) = (Names::default(), W::default());
        body.u32(self.enums.len() as u32);
        for (name, values) in &self.enums {
            body.u32(names.of(name));
            if self.format < 3 { body.u8(values.len() as u8) } else { body.u16(values.len() as u16) };
            for &(value, name) in values {
                if self.format >= 4 {
                    body.u64(value as u64);
                }
                body.u32(names.of(name));
            }
        }
        body.u32(self.structs.len() as u32);
        for (name, parent, slots, fields) in &self.structs {
            body.u32(names.of(name)).u32(parent.map_or(u32::MAX, |parent| names.of(parent))).u16(*slots).u16(fields.len() as u16);
            for &(slot, len, name, typed) in fields {
                body.u16(slot).u8(len).u32(names.of(name));
                names.typed(&mut body, typed);
            }
        }
        let mut whole = W::default();
        whole.u32(names.0.len() as u32);
        for name in &names.0 {
            if self.format < 2 { whole.u8(name.len() as u8) } else { whole.u16(name.len() as u16) };
            whole.0.extend(name.as_bytes());
        }
        whole.0.extend(body.0);
        let packed = self.packing.map_or_else(|| whole.0.clone(), |packing| packing.pack(&whole.0));
        let mut w = W::default();
        w.u16(0x30c4).u8(self.format);
        if self.format >= 1 {
            w.u32(self.stated.is_some().into());
        }
        if let Some((four, five)) = self.stated {
            if self.format >= 5 {
                w.u16(5).u16(4).u16(0).u32(0).i32(1).u8(0);
            }
            w.i32(four).i32(five).i32(1).zeros(20).u32(0);
        }
        w.u8(match self.packing {
            None => 0,
            Some(Packing::Oodle) => 1,
            Some(Packing::Zstd) => 3,
            Some(_) => 9,
        });
        w.u32(packed.len() as u32).u32(whole.0.len() as u32).0.extend(packed);
        w.0
    }
}
