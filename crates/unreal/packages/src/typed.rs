// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::header::Header;
use crate::reference::Name;
use std::borrow::Cow;
use urtext_cursor::{Cursor, Refused};
use urtext_mappings as mappings;

// More names than any type nests.
const MOST: usize = 64;

// A property's type, from the game's mappings or from its tag.
#[derive(Clone, Copy)]
pub(crate) enum Kind<'t, 'p> {
    Mapped(mappings::Kind<'p>),
    Named(&'p Header<'p>, &'t [Node]),
}

// A name in a type, and how many of the types after it are its parameters.
#[derive(Clone, Copy)]
pub(crate) struct Node {
    pub(crate) name: Name,
    pub(crate) inner: u32,
}

const NO_NODE: Node = Node { name: Name { index: 0, number: 0 }, inner: 0 };

// Most types have at most three names, which take no heap memory.
pub(crate) struct Nodes {
    few: [Node; 3],
    len: usize,
    many: Vec<Node>,
}

impl Default for Nodes {
    fn default() -> Self {
        Nodes { few: [NO_NODE; 3], len: 0, many: Vec::new() }
    }
}

impl Nodes {
    pub(crate) fn clear(&mut self) {
        self.len = 0;
        self.many.clear();
    }

    pub(crate) fn push(&mut self, node: Node) {
        if self.len < self.few.len() {
            self.few[self.len] = node;
        } else {
            if self.many.is_empty() {
                self.many.extend(self.few);
            }
            self.many.push(node);
        }
        self.len += 1;
    }
}

impl std::ops::Deref for Nodes {
    type Target = [Node];

    fn deref(&self) -> &[Node] {
        if self.len <= self.few.len() { &self.few[..self.len] } else { &self.many }
    }
}

pub(crate) enum Shape<'t, 'p> {
    Plain(&'p str),
    // `None` if the tag does not say which struct.
    Struct(Option<&'p str>),
    // The type of the number it is written as, or `None` if it is written as a name.
    Enum(Option<Kind<'t, 'p>>, &'p str),
    Array(Kind<'t, 'p>),
    Set(Kind<'t, 'p>),
    Optional(Kind<'t, 'p>),
    Map(Kind<'t, 'p>, Kind<'t, 'p>),
}

impl<'t, 'p> Kind<'t, 'p> {
    pub(crate) fn shape(self) -> Shape<'t, 'p> {
        match self {
            Kind::Mapped(kind) => match kind.shape() {
                mappings::Shape::Plain(name) => Shape::Plain(name),
                mappings::Shape::Struct(name) => Shape::Struct(Some(name)),
                mappings::Shape::Enum(under, name) => Shape::Enum(Some(Kind::Mapped(under)), name),
                mappings::Shape::Array(of) => Shape::Array(Kind::Mapped(of)),
                mappings::Shape::Set(of) => Shape::Set(Kind::Mapped(of)),
                mappings::Shape::Optional(of) => Shape::Optional(Kind::Mapped(of)),
                mappings::Shape::Map(key, value) => Shape::Map(Kind::Mapped(key), Kind::Mapped(value)),
            },
            Kind::Named(package, nodes) => {
                let text = |nodes: &[Node]| nodes.first().map(|node| package.text(node.name));
                let first = inner(nodes);
                let of = first.map(|nodes| Kind::Named(package, nodes));
                match (text(nodes).unwrap_or_default(), of) {
                    ("StructProperty", _) => Shape::Struct(first.and_then(text)),
                    ("EnumProperty", _) => Shape::Enum(None, first.and_then(text).unwrap_or_default()),
                    ("ByteProperty", Some(_)) if first.and_then(text) != Some("None") => Shape::Enum(None, first.and_then(text).unwrap_or_default()),
                    ("ArrayProperty", Some(of)) => Shape::Array(of),
                    ("SetProperty", Some(of)) => Shape::Set(of),
                    ("OptionalProperty", Some(of)) => Shape::Optional(of),
                    ("MapProperty", Some(key)) => match first.and_then(|first| after(nodes, first)) {
                        Some(value) => Shape::Map(key, Kind::Named(package, value)),
                        None => Shape::Plain("MapProperty"),
                    },
                    (name, _) => Shape::Plain(name),
                }
            }
        }
    }

    pub(crate) fn schema(self) -> Option<mappings::Schema<'p>> {
        match self {
            Kind::Mapped(kind) => kind.schema(),
            Kind::Named(..) => None,
        }
    }

    // Whether it is a struct whose name has a number, as one that an author made may have.
    pub(crate) fn numbered(self) -> bool {
        matches!(self, Kind::Named(_, nodes) if inner(nodes).is_some_and(|nodes| nodes[0].name.number != 0))
    }

    pub(crate) fn enumerated(self, value: i64) -> Option<&'p str> {
        match self {
            Kind::Mapped(kind) => kind.enumerated(value),
            Kind::Named(..) => None,
        }
    }

    pub(crate) fn called(self) -> Cow<'p, str> {
        if let (Kind::Named(package, nodes), Shape::Struct(Some(_))) = (self, self.shape()) {
            return inner(nodes).map(|nodes| package.spelled(nodes[0].name)).unwrap_or_default();
        }
        match self.shape() {
            Shape::Struct(name) => name.unwrap_or("StructProperty").into(),
            Shape::Array(of) => format!("an array of {}", of.kind()).into(),
            _ => self.kind().into(),
        }
    }

    fn kind(self) -> &'p str {
        match self.shape() {
            Shape::Plain(name) => name,
            Shape::Struct(_) => "structs",
            Shape::Enum(..) => "EnumProperty",
            Shape::Array(_) => "ArrayProperty",
            Shape::Set(_) => "SetProperty",
            Shape::Optional(_) => "OptionalProperty",
            Shape::Map(..) => "MapProperty",
        }
    }
}

// The first parameter of a type: its node and all those nested in it.
fn inner(nodes: &[Node]) -> Option<&[Node]> {
    let (own, rest) = nodes.split_first()?;
    if own.inner == 0 { None } else { rest.get(..span(rest)?) }
}

fn after<'t>(nodes: &'t [Node], first: &[Node]) -> Option<&'t [Node]> {
    let rest = nodes.get(1 + first.len()..).filter(|_| nodes[0].inner > 1)?;
    rest.get(..span(rest)?)
}

fn span(nodes: &[Node]) -> Option<usize> {
    let mut left = 1u32;
    for (n, node) in nodes.iter().enumerate() {
        left = (left - 1).checked_add(node.inner)?;
        if left == 0 {
            return Some(n + 1);
        }
    }
    None
}

// How a tag states its type from Unreal 5.4 on.
pub(crate) fn complete(c: &mut Cursor, package: &Header, nodes: &mut Nodes) -> Result<(), Refused> {
    nodes.clear();
    while span(nodes).is_none() {
        if nodes.len() == MOST {
            return Err(Refused::Malformed("a property's type"));
        }
        nodes.push(Node { name: package.name(c)?, inner: c.u32()? });
    }
    Ok(())
}
