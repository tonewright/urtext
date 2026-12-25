// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::{Packing, W};

/// A type a fixture mappings file gives a property.
#[derive(Clone, Copy)]
pub enum Typed {
    /// One of its own, by the number the file gives it (2 for `IntProperty`).
    Plain(u8),
    /// A struct.
    Struct(&'static str),
    /// An enumeration written as this.
    Enum(&'static Typed, &'static str),
    /// An array.
    Array(&'static Typed),
    /// A set.
    Set(&'static Typed),
    /// One or none.
    Optional(&'static Typed),
    /// A map.
    Map(&'static Typed, &'static Typed),
}

/// A property of a fixture mappings file: its number in its struct, how many of them its array holds, its name and its type.
pub type Slot = (u16, u8, &'static str, Typed);

/// A fixture mappings file.
#[derive(Clone)]
pub struct Usmap {
    /// The file's version, 0 to 5.
    pub format: u8,
    /// How it is packed.
    pub packing: Option<Packing>,
    /// The engine's file versions it states, Unreal 4's and Unreal 5's, where it does.
    pub stated: Option<(i32, i32)>,
    /// Each enumeration and its values.
    pub enums: Vec<(&'static str, Vec<(i64, &'static str)>)>,
    /// Each struct: its name, its parent's, how many properties it numbers, and those a package could hold.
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
    /// The file's bytes.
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
