// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::typed::{complete, Kind, Node, Nodes, Shape};
use crate::{Name, Header};
use std::borrow::Cow;
use urtext_cursor::{Cursor, Refused};
use urtext_mappings::Schema;

// Where a tag may say more of itself, and where it says its type whole.
const EXTENDED: i32 = 1011;
const COMPLETE: i32 = 1012;
const INDEXED: u8 = 0x1;
const KNOWN: u8 = 0x2;
const EXTENSIONS: u8 = 0x4;
const NATIVE: u8 = 0x8;
const TRUE: u8 = 0x10;
const OVERRIDES: u8 = 0x2;

/// A property's name, as its package stores it or as its game's mappings spell it.
#[derive(Clone, Copy)]
pub(crate) enum Word<'s> {
    Stored(Name),
    Told(&'s str),
}

/// A property an object or a struct states.
pub(crate) struct Stated<'s, 'p, 'a> {
    pub(crate) name: Word<'p>,
    // Its place in a fixed array.
    pub(crate) index: u32,
    pub(crate) kind: Kind<'s, 'p>,
    pub(crate) held: Held<'a>,
}

pub(crate) enum Held<'a> {
    // Every byte of it is zero, and none is written.
    Zero,
    // Written next, its length not said.
    Next,
    // Its bytes, and what its tag says of them.
    Whole(&'a [u8], Marks),
}

#[derive(Clone, Copy, Default)]
pub(crate) struct Marks {
    // What it is, where it is a boolean.
    pub(crate) truth: bool,
    // Whether its struct is written its own way; no tag before Unreal 5.4 says so.
    pub(crate) native: bool,
}

/// What states properties: an object of a class or a struct, by its schema where the mappings hold it.
#[derive(Clone, Copy)]
pub(crate) struct Of<'s> {
    pub(crate) schema: Option<Schema<'s>>,
    pub(crate) object: bool,
    // Its name, where it is known.
    pub(crate) named: &'s str,
}

impl<'s> Of<'s> {
    /// What states a struct's properties.
    pub(crate) fn structure(schema: Option<Schema<'s>>, named: &'s str) -> Of<'s> {
        Of { schema, object: false, named }
    }

    /// What states the properties of the struct `kind` is.
    pub(crate) fn kind(kind: Kind<'_, 's>) -> Of<'s> {
        Of::structure(kind.schema(), if let Shape::Struct(Some(name)) = kind.shape() { name } else { "" })
    }
}

pub(crate) type Seen<'f, 'p, 'a> = dyn FnMut(&mut Cursor<'a>, Stated<'_, 'p, 'a>) -> Result<(), Refused> + 'f;

/// Gives `seen` each property stated next in `c`, by the mappings' numbers or by tags; where one is [`Held::Next`], `seen`
/// reads it from the cursor it is given.
pub(crate) fn each<'p, 'a>(c: &mut Cursor<'a>, package: &'p Header, of: Of<'p>, seen: &mut Seen<'_, 'p, 'a>) -> Result<(), Refused> {
    match package.unversioned {
        true => match (of.schema, package.mappings) {
            (Some(schema), _) => numbered(c, schema, seen),
            (None, Some(_)) if of.named.is_empty() => Err(Refused::unsupported("a class or struct made in the game's editor")),
            (None, Some(_)) => Err(Refused::Unmapped(of.named.to_string())),
            (None, None) => Err(Refused::Unversioned),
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
                None => return Err(Refused::Layout("a property the mappings do not number")),
            }
            slot = slot.saturating_add(1);
        }
    }
    Ok(())
}

// Properties stated one after another: how many are passed over before them, how many they are, and whether a bit of the mask
// says of each if it is zero.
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

pub(crate) struct Head {
    pub(crate) size: usize,
    index: u32,
    marks: Marks,
}

/// The rest of a tag, its name read: its type into `nodes`.
pub(crate) fn head(c: &mut Cursor, package: &Header, nodes: &mut Nodes) -> Result<Head, Refused> {
    let sized = |c: &mut Cursor| usize::try_from(c.i32()?).map_err(|_| Refused::Layout("a property's size"));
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
