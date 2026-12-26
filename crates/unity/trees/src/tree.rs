// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt;

use urtext_cursor::{Cursor, Refused};

use crate::names::built_in;

// The first format whose nodes end in the hash of a type they refer to.
const WITH_REFERRED: u32 = 19;
const NODE: usize = 24;
const NODE_WITH_REFERRED: usize = 32;
const ARRAY: u8 = 1;
const ALIGNED: u32 = 0x4000;
const BUILT_IN: u32 = 1 << 31;
const MANAGED: [&str; 2] = ["ManagedReferencesRegistry", "ReferencedObjectData"];
// Longer than the name of any type or field. It bounds the search for a name's end.
const LONGEST: usize = 4096;
const NAME: Refused = Refused::Malformed("a name in a type tree");

/// How the objects of one type are stored: their fields in order, each with its name, its type and its own fields.
pub struct Tree {
    pub(crate) nodes: Vec<Node>,
    names: Box<str>,
    // The nodes as they were stored, to tell whether another file holds the same tree.
    held: Box<[u8]>,
}

pub(crate) struct Stored<'a> {
    count: usize,
    nodes: &'a [u8],
    names: &'a [u8],
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Node {
    kind: Word,
    name: Word,
    pub(crate) shape: Shape,
    // The node after the last one that lies in this one.
    pub(crate) end: u32,
    // Whether the value is followed by padding to a multiple of four bytes.
    pub(crate) aligned: bool,
    // The size of every value of this node without its padding, if they have one size and hold no padding.
    pub(crate) size: Option<u32>,
}

#[derive(Clone, Copy, Debug)]
enum Word {
    BuiltIn(&'static str),
    Own(u32, u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Shape {
    Bool,
    Signed,
    Unsigned,
    Float,
    Reference,
    // A count, then that many of the node two further on.
    Array,
    // A count, then that many bytes.
    Bytes,
    Text,
    // A type around an array and nothing else, as `vector` and `map` are.
    Around,
    Struct,
    Unread,
    // An object of a type that the file names beside it, stored where the field is.
    Managed,
}

impl fmt::Debug for Tree {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Tree").field("kind", &self.kind()).field("nodes", &self.nodes.len()).finish_non_exhaustive()
    }
}

impl Tree {
    pub(crate) fn of(stored: &Stored) -> Result<Tree, Refused> {
        let Stored { count, nodes, names } = *stored;
        let names = std::str::from_utf8(names).map_err(|_| NAME)?;
        let mut tree = Tree { nodes: Vec::with_capacity(count), names: names.into(), held: nodes.into() };
        let mut open: Vec<usize> = Vec::new();
        let (mut c, width) = (Cursor::new(nodes), nodes.len() / count.max(1));
        for n in 0..count {
            c.seek(n * width + 2)?;
            let (level, flags) = (usize::from(c.u8()?), c.u8()?);
            if level > open.len() || level == 0 && n > 0 {
                return Err(Refused::Malformed("the level of a type tree's node"));
            }
            for closed in open.drain(level..) {
                tree.nodes[closed].end = n as u32;
            }
            open.push(n);
            let (kind, name) = (tree.word(c.u32()?)?, tree.word(c.u32()?)?);
            let size = u32::try_from(c.i32()?).ok();
            c.skip(4)?;
            let shape = if flags & ARRAY != 0 { Shape::Array } else { Shape::Struct };
            tree.nodes.push(Node { kind, name, shape, end: count as u32, aligned: c.u32()? & ALIGNED != 0, size });
        }
        if count == 0 {
            return Err(Refused::Malformed("a type tree without a node"));
        }
        for n in (0..count).rev() {
            (tree.nodes[n].shape, tree.nodes[n].size) = tree.shaped(n)?;
        }
        Ok(tree)
    }

    pub(crate) fn is_stored(&self, stored: &Stored) -> bool {
        *self.held == *stored.nodes && self.names.as_bytes() == stored.names
    }

    /// The name of the objects' class (`Texture2D`).
    pub fn kind(&self) -> &str {
        self.kind_of(0)
    }

    pub(crate) fn kind_of(&self, node: usize) -> &str {
        self.spelled(self.nodes[node].kind)
    }

    pub(crate) fn name_of(&self, node: usize) -> &str {
        self.spelled(self.nodes[node].name)
    }

    pub(crate) fn fields(&self, node: usize) -> impl Iterator<Item = usize> + '_ {
        let end = self.nodes[node].end as usize;
        let within = move |at: usize| Some(at).filter(|&at| at < end);
        std::iter::successors(within(node + 1), move |&at| within(self.nodes[at].end as usize))
    }

    fn spelled(&self, word: Word) -> &str {
        match word {
            Word::BuiltIn(name) => name,
            Word::Own(at, len) => &self.names[at as usize..][..len as usize],
        }
    }

    fn word(&self, at: u32) -> Result<Word, Refused> {
        if at & BUILT_IN != 0 {
            let offset = at & !BUILT_IN;
            return built_in(offset).map(Word::BuiltIn).ok_or_else(|| Refused::Unsupported(format!("a type tree with the built-in name at {offset}").into()));
        }
        let held = self.names.get(at as usize..).ok_or(NAME)?.as_bytes();
        let name = Cursor::new(&held[..held.len().min(LONGEST)]).until_null().map_err(|_| NAME)?;
        Ok(Word::Own(at, name.len() as u32))
    }

    // The nodes after `n` are shaped already.
    fn shaped(&self, n: usize) -> Result<(Shape, Option<u32>), Refused> {
        let node = &self.nodes[n];
        let kind = self.kind_of(n);
        if MANAGED.contains(&kind) {
            return Ok((Shape::Managed, None));
        }
        let mut fields = self.fields(n);
        let (first, second, more) = (fields.next(), fields.next(), fields.next().is_some());
        if node.shape == Shape::Array {
            let (Some(count), Some(of), false) = (first, second, more) else { return Err(Refused::Malformed("an array in a type tree")) };
            let (count, of) = (&self.nodes[count], self.nodes[of]);
            if !matches!((count.shape, count.size, count.aligned), (Shape::Signed | Shape::Unsigned, Some(4), false)) {
                return Err(Refused::Malformed("an array's count in a type tree"));
            }
            let bytes = matches!((of.shape, of.size, of.aligned), (Shape::Signed | Shape::Unsigned, Some(1), false));
            return Ok((if bytes { Shape::Bytes } else { Shape::Array }, None));
        }
        let Some(first) = first else {
            let Some(size) = node.size else { return Ok((Shape::Managed, None)) };
            let shape = match (kind, size) {
                (_, 0) => Shape::Struct,
                ("bool", 1) => Shape::Bool,
                ("SInt8", 1) | ("SInt16" | "short", 2) | ("SInt32" | "int", 4) | ("SInt64" | "long long", 8) => Shape::Signed,
                ("UInt8" | "char", 1) | ("UInt16" | "unsigned short", 2) => Shape::Unsigned,
                ("UInt32" | "unsigned int" | "Type*", 4) | ("UInt64" | "unsigned long long" | "FileSize", 8) => Shape::Unsigned,
                ("float", 4) | ("double", 8) => Shape::Float,
                _ => Shape::Unread,
            };
            return Ok((shape, Some(size)));
        };
        if second.is_none() && self.name_of(first) == "Array" {
            match self.nodes[first].shape {
                Shape::Bytes if kind == "string" => return Ok((Shape::Text, None)),
                Shape::Bytes | Shape::Array => return Ok((Shape::Around, None)),
                _ => {}
            }
        }
        let size = self.fields(n).try_fold(0u32, |size, field| {
            let field = &self.nodes[field];
            size.checked_add(field.size.filter(|_| !field.aligned)?)
        });
        let refers = kind.starts_with("PPtr<") && !more && size == Some(12) && self.nodes[first].size == Some(4);
        Ok((if refers { Shape::Reference } else { Shape::Struct }, size))
    }
}

impl<'a> Stored<'a> {
    pub(crate) fn read(c: &mut Cursor<'a>, format: u32) -> Result<Stored<'a>, Refused> {
        let (count, names) = (c.u32()? as usize, c.u32()? as usize);
        let width = if format >= WITH_REFERRED { NODE_WITH_REFERRED } else { NODE };
        Ok(Stored { count, nodes: c.take(count.checked_mul(width).ok_or(Refused::Short)?)?, names: c.take(names)? })
    }
}
