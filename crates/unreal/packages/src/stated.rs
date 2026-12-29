// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::typed::{complete, Kind, Node, Nodes, Shape};
use crate::header::Header;
use crate::object::Object;
use crate::reference::Name;
use std::borrow::Cow;
use urtext_cursor::{Cursor, Refused};
use urtext_mappings::Schema;

// The versions from which a tag may have extensions, and from which it states its complete type.
const EXTENDED: i32 = 1011;
const COMPLETE: i32 = 1012;
const INDEXED: u8 = 0x1;
const KNOWN: u8 = 0x2;
const EXTENSIONS: u8 = 0x4;
const NATIVE: u8 = 0x8;
const TRUE: u8 = 0x10;
const OVERRIDES: u8 = 0x2;

#[derive(Clone, Copy)]
pub(crate) enum Word<'s> {
    Stored(Name),
    Told(&'s str),
}

pub(crate) struct Stated<'s, 'p, 'a> {
    pub(crate) name: Word<'p>,
    pub(crate) index: u32,
    pub(crate) kind: Kind<'s, 'p>,
    pub(crate) held: Held<'a>,
}

pub(crate) enum Held<'a> {
    // All zeros, with no bytes written.
    Zero,
    // The bytes come next, and nothing states their size.
    Next,
    Whole(&'a [u8], Marks),
}

#[derive(Clone, Copy, Default)]
pub(crate) struct Marks {
    // The value of a boolean, which its tag holds.
    pub(crate) truth: bool,
    // Whether the struct has its own serializer. Only tags of Unreal 5.4 and later say so.
    pub(crate) native: bool,
}

// Whose properties are read: an object's or a struct's.
#[derive(Clone, Copy)]
pub(crate) struct Of<'s> {
    pub(crate) schema: Option<Schema<'s>>,
    pub(crate) object: bool,
    // Empty if unknown.
    pub(crate) named: &'s str,
}

impl<'s> Of<'s> {
    pub(crate) fn object(object: Object<'s>) -> Of<'s> {
        let (package, named) = (object.header(), object.class().unwrap_or_default());
        Of { schema: package.mappings.filter(|_| package.unversioned).and_then(|mappings| mappings.schema(named)), object: true, named }
    }

    pub(crate) fn structure(schema: Option<Schema<'s>>, named: &'s str) -> Of<'s> {
        Of { schema, object: false, named }
    }

    pub(crate) fn kind(kind: Kind<'_, 's>) -> Of<'s> {
        Of::structure(kind.schema(), if let Shape::Struct(Some(name)) = kind.shape() { name } else { "" })
    }
}

pub(crate) type Seen<'f, 'p, 'a> = dyn FnMut(&mut Cursor<'a>, Stated<'_, 'p, 'a>) -> Result<(), Refused> + 'f;

// Calls `seen` with each property. If the property is `Held::Next`, `seen` must read its value from the cursor.
pub(crate) fn each<'p, 'a>(c: &mut Cursor<'a>, package: &'p Header, of: Of<'p>, seen: &mut Seen<'_, 'p, 'a>) -> Result<(), Refused> {
    match package.unversioned {
        true => match (of.schema, package.mappings) {
            (Some(schema), _) => numbered(c, schema, seen),
            (None, Some(_)) if of.named.is_empty() => Err(Refused::unsupported("a class or struct made in the game's editor")),
            (None, Some(_)) => Err(Refused::NoLayoutOf(of.named.to_string())),
            (None, None) => Err(Refused::NoLayouts),
        },
        false => tagged(c, package, of.object, seen),
    }
}

fn numbered<'p, 'a>(c: &mut Cursor<'a>, schema: Schema<'p>, seen: &mut Seen<'_, 'p, 'a>) -> Result<(), Refused> {
    let start = c.at();
    let (mut last, mut masked) = (false, 0usize);
    while !last {
        let run = Run::of(c.u16()?);
        last = run.last;
        masked += if run.masked { run.count as usize } else { 0 };
    }
    let mut runs = Cursor::new(c.since(start));
    let mask = c.take(match masked {
        0 => 0,
        1..=8 => 1,
        9..=16 => 2,
        _ => 4 * masked.div_ceil(32),
    })?;
    let (mut slot, mut bit) = (0u32, 0);
    while runs.left() > 0 {
        let run = Run::of(runs.u16()?);
        slot = run.skipped.saturating_add(slot);
        for _ in 0..run.count {
            let zero = run.masked && mask[bit / 8] >> (bit % 8) & 1 != 0;
            bit += usize::from(run.masked);
            match schema.field(slot) {
                Some(field) => seen(c, Stated { name: Word::Told(field.name), index: field.index.into(), kind: Kind::Mapped(field.kind), held: if zero { Held::Zero } else { Held::Next } })?,
                None if zero => {}
                None => return Err(Refused::Malformed("the number of a property")),
            }
            slot = slot.saturating_add(1);
        }
    }
    Ok(())
}

// Properties stated one after another: how many are skipped before them, how many there are, and whether the zero mask
// has a bit for each.
struct Run {
    skipped: u32,
    count: u32,
    masked: bool,
    last: bool,
}

impl Run {
    fn of(word: u16) -> Run {
        Run { skipped: u32::from(word & 0x7f), count: u32::from(word >> 9), masked: word & 0x80 != 0, last: word & 0x100 != 0 }
    }
}

fn tagged<'p, 'a>(c: &mut Cursor<'a>, package: &'p Header, object: bool, seen: &mut Seen<'_, 'p, 'a>) -> Result<(), Refused> {
    if object && package.versions.since(EXTENDED)? && c.u8()? & OVERRIDES != 0 {
        c.skip(1)?;
    }
    let mut nodes = Nodes::default();
    loop {
        let name = package.name(c)?;
        if package.is(name, "None") {
            return Ok(());
        }
        let head = head(c, package, &mut nodes)?;
        let held = Held::Whole(c.take(head.size)?, head.marks);
        seen(c, Stated { name: Word::Stored(name), index: head.index, kind: Kind::Named(package, &nodes), held })?;
    }
}

struct Head {
    size: usize,
    index: u32,
    marks: Marks,
}

// An array of structs has one tag before its first element, which names the struct.
pub(crate) fn element_tag(c: &mut Cursor, package: &Header, nodes: &mut Nodes) -> Result<(), Refused> {
    package.name(c)?;
    if head(c, package, nodes)?.size == c.left() { Ok(()) } else { Err(Refused::Malformed("an array's size")) }
}

fn head(c: &mut Cursor, package: &Header, nodes: &mut Nodes) -> Result<Head, Refused> {
    let sized = |c: &mut Cursor| usize::try_from(c.i32()?).map_err(|_| Refused::Malformed("a property's size"));
    if package.versions.since(COMPLETE)? {
        complete(c, package, nodes)?;
        let (size, flags) = (sized(c)?, c.u8()?);
        let index = if flags & INDEXED != 0 { c.u32()? } else { 0 };
        c.skip(if flags & KNOWN != 0 { 16 } else { 0 })?;
        if flags & EXTENSIONS != 0 {
            extended(c)?;
        }
        return Ok(Head { size, index, marks: Marks { truth: flags & TRUE != 0, native: flags & NATIVE != 0 } });
    }
    let kind = package.name(c)?;
    let (size, index) = (sized(c)?, c.u32()?);
    let mut truth = false;
    let inner = match package.text(kind) {
        "StructProperty" | "ByteProperty" | "EnumProperty" | "ArrayProperty" | "SetProperty" | "OptionalProperty" => 1,
        "MapProperty" => 2,
        _ => 0,
    };
    nodes.clear();
    nodes.push(Node { name: kind, inner });
    for _ in 0..inner {
        nodes.push(Node { name: package.name(c)?, inner: 0 });
    }
    match package.text(kind) {
        "StructProperty" => c.skip(16)?,
        "BoolProperty" => truth = c.u8()? != 0,
        _ => {}
    }
    if c.u8()? != 0 {
        c.skip(16)?;
    }
    if package.versions.since(EXTENDED)? {
        extended(c)?;
    }
    Ok(Head { size, index, marks: Marks { truth, native: false } })
}

fn extended(c: &mut Cursor) -> Result<(), Refused> {
    if c.u8()? & OVERRIDES != 0 { c.skip(1 + 4) } else { Ok(()) }
}

impl<'p> Word<'p> {
    pub(crate) fn stored(self) -> Option<Name> {
        match self {
            Word::Stored(name) => Some(name),
            Word::Told(_) => None,
        }
    }

    pub(crate) fn spelled(self, package: &'p Header) -> Cow<'p, str> {
        match self {
            Word::Stored(name) => package.spelled(name),
            Word::Told(name) => name.into(),
        }
    }
}
