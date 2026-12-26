// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::borrow::Cow;
use std::collections::hash_map::Entry;

use urtext_blocks::{Blocks, Codec};
use urtext_cursor::{Cursor, Refused};
use urtext_fields::Fields;
use urtext_names::folded;

use crate::mappings::{Mappings, Names, Stored, Struct, Type, NONE};

const MAGIC: u16 = 0x30c4;
const VERSIONED: u8 = 1;
const LONG_NAMES: u8 = 2;
const LARGE_ENUMS: u8 = 3;
const EXPLICIT_VALUES: u8 = 4;
const ENGINE_NAMED: u8 = 5;
// Five times the size of the largest game's file. A packed file could otherwise ask for a thousand times its length.
const LARGEST: usize = 8 << 20;
// The engine's own limit of 1,024 characters, at up to three bytes each.
const LONGEST_NAME: usize = 1024 * 3;
// Deeper than types are nested in any real file, and shallow enough for the stack of a small thread.
const DEEPEST: usize = 32;
// The property types, by the number a file gives them. Those that state more than a number are matched by name.
const TYPES: [&str; 37] = [
    "ByteProperty", "BoolProperty", "IntProperty", "FloatProperty", "ObjectProperty", "NameProperty", "DelegateProperty", "DoubleProperty",
    "ArrayProperty", "StructProperty", "StrProperty", "TextProperty", "InterfaceProperty", "MulticastDelegateProperty", "WeakObjectProperty",
    "LazyObjectProperty", "AssetObjectProperty", "SoftObjectProperty", "UInt64Property", "UInt32Property", "UInt16Property", "Int64Property",
    "Int16Property", "Int8Property", "MapProperty", "SetProperty", "EnumProperty", "FieldPathProperty", "OptionalProperty", "Utf8StrProperty",
    "AnsiStrProperty", "ClassProperty", "MulticastInlineDelegateProperty", "SoftClassProperty", "VerseStringProperty", "VerseDynamicProperty",
    "VerseFunctionProperty",
];

impl Mappings {
    /// Reads a `.usmap` file of version 0 to 5, uncompressed or packed by Oodle or Zstandard. Another packing fails
    /// with [`Refused::Compression`], and more than 8 MB unpacked with [`Refused::Malformed`].
    pub fn read(bytes: &[u8]) -> Result<Mappings, Refused> {
        let mut c = Cursor::new(bytes);
        if c.u16()? != MAGIC {
            return Err(Refused::Magic);
        }
        let format = c.u8()?;
        if format > ENGINE_NAMED {
            return Err(Refused::Version(format.into()));
        }
        let version = if format >= VERSIONED && c.bool()? { stated(&mut c, format)? } else { None };
        let codec = c.u8()?;
        let (packed, size) = (c.u32()? as usize, c.u32()?);
        let packed = c.take(packed)?;
        if size as usize > LARGEST {
            return Err(Refused::Malformed("a mappings file's size"));
        }
        let body = match codec {
            0 if packed.len() == size as usize => Cow::Borrowed(packed),
            0 => return Err(Refused::Malformed("a mappings file's size")),
            1 => unpacked(Codec::Oodle, packed, size)?,
            2 => return Err(Refused::Compression("Brotli".to_string())),
            3 => unpacked(Codec::Zstd, packed, size)?,
            n => return Err(Refused::Compression(format!("codec {n}"))),
        };
        let mut mappings = body_of(&mut Cursor::new(&body), format)?;
        mappings.version = version;
        Ok(mappings)
    }
}

fn stated(c: &mut Cursor, format: u8) -> Result<Option<i32>, Refused> {
    if format >= ENGINE_NAMED {
        c.skip(2 * 3 + 4)?;
        c.fstring()?;
    }
    let (four, five) = (c.i32()?, c.i32()?);
    c.list(20)?;
    c.skip(4)?;
    Ok(Some(if five > 0 { five } else { four }).filter(|&version| version > 0))
}

fn unpacked(codec: Codec, packed: &[u8], size: u32) -> Result<Cow<'static, [u8]>, Refused> {
    let mut out = Vec::new();
    Blocks::default().put(codec, packed, size.into(), 0..size.into(), &mut out, 0)?;
    Ok(Cow::Owned(out))
}

struct Body<'c, 'a> {
    c: &'c mut Cursor<'a>,
    // For the number of each name, the first number whose name is equal to it, ASCII case ignored.
    once: Vec<u32>,
}

impl Body<'_, '_> {
    fn name(&mut self) -> Result<u32, Refused> {
        match self.c.u32()? {
            NONE => Ok(NONE),
            n => self.once.get(n as usize).copied().ok_or(Refused::Malformed("a name")),
        }
    }

    fn told(&mut self) -> Result<u32, Refused> {
        self.name().and_then(|n| if n == NONE { Err(Refused::Malformed("a name")) } else { Ok(n) })
    }

    fn kind(&mut self, types: &mut Vec<Type>, depth: usize) -> Result<u32, Refused> {
        if depth == DEEPEST {
            return Err(Refused::Malformed("a type"));
        }
        let kind = TYPES.get(usize::from(self.c.u8()?)).copied().unwrap_or("Unknown");
        let kind = match kind {
            "EnumProperty" => Type::Enum(self.kind(types, depth + 1)?, self.name()?),
            "StructProperty" => Type::Struct(self.name()?),
            "ArrayProperty" => Type::Array(self.kind(types, depth + 1)?),
            "SetProperty" => Type::Set(self.kind(types, depth + 1)?),
            "OptionalProperty" => Type::Optional(self.kind(types, depth + 1)?),
            "MapProperty" => Type::Map(self.kind(types, depth + 1)?, self.kind(types, depth + 1)?),
            kind => Type::Plain(kind),
        };
        types.push(kind);
        Ok(types.len() as u32 - 1)
    }

    fn values(&mut self, format: u8, values: &mut Vec<(i64, u32)>) -> Result<(), Refused> {
        for n in 0..if format >= LARGE_ENUMS { self.c.u16()? } else { self.c.u8()?.into() } {
            let value = if format >= EXPLICIT_VALUES { self.c.i64()? } else { n.into() };
            values.push((value, self.told()?));
        }
        Ok(())
    }
}

fn body_of(c: &mut Cursor, format: u8) -> Result<Mappings, Refused> {
    let (names, once) = names(c, format)?;
    let mut held = Mappings { struct_of: vec![NONE; once.len()], enum_of: vec![0..0; once.len()], names, ..Mappings::default() };
    let mut body = Body { c, once };
    for _ in 0..body.c.count()? {
        let (of, from) = (body.told()? as usize, held.values.len());
        body.values(format, &mut held.values)?;
        // If a file states an enumeration twice, the first is the game's.
        if held.enum_of[of].is_empty() {
            held.values[from..].sort_by_key(|&(value, _)| value);
            held.enum_of[of] = from as u32..held.values.len() as u32;
        } else {
            held.values.truncate(from);
        }
    }
    for _ in 0..body.c.count()? {
        let (name, parent, slots) = (body.told()?, body.name()?, body.c.u16()?);
        let from = held.fields.len();
        for _ in 0..body.c.u16()? {
            let (slot, len, name) = (body.c.u16()?, body.c.u8()?, body.told()?);
            let kind = body.kind(&mut held.types, 0)?;
            held.fields.push(Stored { slot, len, name, kind });
        }
        held.fields[from..].sort_by_key(|field| field.slot);
        held.struct_of[name as usize] = held.structs.len() as u32;
        held.structs.push(Struct { name, parent, slots, fields: from as u32..held.fields.len() as u32 });
    }
    Ok(held)
}

fn names(c: &mut Cursor, format: u8) -> Result<(Names, Vec<u32>), Refused> {
    let (mut names, mut once) = (Names::default(), Vec::new());
    for n in 0..c.count()? as u32 {
        let len = if format >= LONG_NAMES { usize::from(c.u16()?) } else { c.u8()?.into() };
        if len > LONGEST_NAME {
            return Err(Refused::Malformed("a name's length"));
        }
        let name = String::from_utf8_lossy(c.take(len)?);
        names.text.push_str(&name);
        names.ends.push(u32::try_from(names.text.len()).map_err(|_| Refused::Malformed("a name's length"))?);
        once.push(match names.first.entry(folded(&name).into()) {
            Entry::Occupied(first) => *first.get(),
            Entry::Vacant(first) => *first.insert(n),
        });
    }
    Ok((names, once))
}
