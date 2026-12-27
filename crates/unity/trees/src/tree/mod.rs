// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

mod shape;

use std::fmt;

use urtext_cursor::{Cursor, Refused};

use crate::hash::{Digest, Hash128};
use crate::names::built_in;
pub(crate) use shape::{plain_size, Shape};

// The first format whose nodes end in a hash, of the type they refer to.
const HASHED: u32 = 19;
const NODE: usize = 24;
const NODE_HASHED: usize = 32;
const NAMED: &str = "m_Name";
const ARRAY: u8 = 1;
const ALIGNED: u32 = 0x4000;
const BUILT_IN: u32 = 1 << 31;
// Longer than the name of any type or field. It bounds the search for a name's end.
const LONGEST: usize = 4096;
const NAME: Refused = Refused::Malformed("a name in a type tree");

/// How the objects of one [`Kind`](crate::Kind) are stored: their fields in order, each with its name, its type and its
/// own fields.
pub struct Tree {
    // In the order they are stored: each is followed by those in it.
    nodes: Vec<Node>,
    names: Box<str>,
    // The field that is the object's name.
    named: Option<u32>,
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
    // The name of its type.
    of: Word,
    // The name of the field it is.
    name: Word,
    pub(crate) shape: Shape,
    // The node after the last one that lies in this one.
    end: u32,
    // Whether the value is followed by padding to a multiple of four bytes.
    pub(crate) aligned: bool,
    // The size of every value of this node without its padding, if they have one size and hold no padding.
    pub(crate) size: Option<u32>,
}

// A node as a file states it.
pub(crate) struct Raw {
    pub(crate) version: u16,
    pub(crate) level: u8,
    pub(crate) array: bool,
    // The offsets of its type and its name.
    pub(crate) of: u32,
    pub(crate) name: u32,
    // Negative if its values differ in size.
    pub(crate) size: i32,
    pub(crate) aligned: bool,
}

#[derive(Clone, Copy, Debug)]
enum Word {
    BuiltIn(&'static str),
    Own(u32, u32),
}

impl fmt::Debug for Tree {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Tree").field("class", &self.class()).field("nodes", &self.nodes.len()).finish_non_exhaustive()
    }
}

impl Tree {
    pub(crate) fn of(stored: &Stored) -> Result<Tree, Refused> {
        Tree::read(stored).map_err(|(_, why)| why)
    }

    // Fails with the number of the node at fault.
    pub(crate) fn read(stored: &Stored) -> Result<Tree, (usize, Refused)> {
        let Stored { count, nodes, names } = *stored;
        let names = std::str::from_utf8(names).map_err(|_| (0, NAME))?;
        let mut tree = Tree { nodes: Vec::with_capacity(count), names: names.into(), named: None, held: nodes.into() };
        let (mut stated, mut open) = (Vec::with_capacity(count), Vec::<usize>::new());
        for (n, raw) in stored.raw().enumerate() {
            let level = usize::from(raw.level);
            if level > open.len() || level == 0 && n > 0 {
                return Err((n, Refused::Malformed("the level of a type tree's node")));
            }
            for closed in open.drain(level..) {
                tree.nodes[closed].end = n as u32;
            }
            open.push(n);
            let word = |at| tree.word(at).map_err(|why| (n, why));
            let (of, name) = (word(raw.of)?, word(raw.name)?);
            stated.push((raw.array, u32::try_from(raw.size).ok()));
            tree.nodes.push(Node { of, name, shape: Shape::Unread, end: count as u32, aligned: raw.aligned, size: None });
        }
        if count == 0 {
            return Err((0, Refused::Malformed("a type tree without a node")));
        }
        // A node's shape depends on those of the nodes in it, which follow it.
        for (n, (array, size)) in stated.into_iter().enumerate().rev() {
            (tree.nodes[n].shape, tree.nodes[n].size) = if array { (tree.array(n).map_err(|why| (n, why))?, None) } else { tree.shaped(n, size) };
        }
        let named = tree.fields(0).find(|&field| tree.name_of(field) == NAMED && tree.nodes[field].shape == Shape::Text);
        Ok(Tree { named: named.map(|field| field as u32), ..tree })
    }

    pub(crate) fn stored(&self) -> Stored<'_> {
        Stored { count: self.nodes.len(), nodes: &self.held, names: self.names.as_bytes() }
    }

    pub(crate) fn is_stored(&self, stored: &Stored) -> bool {
        *self.held == *stored.nodes && self.names.as_bytes() == stored.names
    }

    // Whether every node of `other` is the same, wherever its names lie.
    pub(crate) fn is_same(&self, other: &Tree) -> bool {
        let stated = |raw: Raw| (raw.version, raw.level, raw.array, raw.size, raw.aligned);
        let words = |tree: &Tree, n| (tree.type_of(n), tree.name_of(n)) == (self.type_of(n), self.name_of(n));
        self.nodes.len() == other.nodes.len() && self.stored().raw().map(stated).eq(other.stored().raw().map(stated)) && (0..self.nodes.len()).all(|n| words(other, n))
    }

    // Tells the tree from any other, also from one of the same `hash`.
    pub(crate) fn digest(&self) -> Hash128 {
        let mut digest = Digest::new();
        digest.add(&self.held);
        digest.add(self.names.as_bytes());
        digest.end()
    }

    /// The name of the objects' class (`Texture2D`).
    pub fn class(&self) -> &str {
        self.type_of(0)
    }

    /// Returns the hash that the engine gives the tree. It is that of its [`Kind`](crate::Kind), except for a script's. It is
    /// of the type, name, size, version and padding of each field in order, and not of which field lies in which.
    pub fn hash(&self) -> Hash128 {
        let mut digest = Digest::new();
        for (n, raw) in self.stored().raw().enumerate() {
            [self.type_of(n), self.name_of(n)].iter().for_each(|word| digest.add(word.as_bytes()));
            digest.add([raw.size, raw.array.into(), raw.version.into(), if raw.aligned { ALIGNED as i32 } else { 0 }].map(i32::to_le_bytes).as_flattened());
        }
        digest.end()
    }

    /// Whether the objects state a name, as a texture does and a transform does not.
    pub fn is_named(&self) -> bool {
        self.named.is_some()
    }

    pub(crate) fn named(&self) -> Option<usize> {
        self.named.map(|field| field as usize)
    }

    pub(crate) fn type_of(&self, node: usize) -> &str {
        self.spelled(self.nodes[node].of)
    }

    pub(crate) fn name_of(&self, node: usize) -> &str {
        self.spelled(self.nodes[node].name)
    }

    pub(crate) fn node(&self, node: usize) -> &Node {
        &self.nodes[node]
    }

    // Returns the field of `node` that follows `last`, or its first.
    pub(crate) fn next_field(&self, node: usize, last: Option<usize>) -> Option<usize> {
        let next = last.map_or(node + 1, |last| self.nodes[last].end as usize);
        Some(next).filter(|&next| next < self.nodes[node].end as usize)
    }

    pub(crate) fn fields(&self, node: usize) -> impl Iterator<Item = usize> + '_ {
        std::iter::successors(self.next_field(node, None), move |&last| self.next_field(node, Some(last)))
    }

    // Returns the node of an array's elements, which follows that of its count.
    pub(crate) fn element(&self, array: usize) -> usize {
        array + 2
    }

    // Returns the array in a node of [`Shape::Around`].
    pub(crate) fn inner(&self, around: usize) -> usize {
        around + 1
    }

    // The distance from one value of `node` to the next, if it is always the same.
    pub(crate) fn packed(&self, node: usize) -> Option<usize> {
        let held = &self.nodes[node];
        held.size.filter(|_| !held.aligned).map(|size| size as usize)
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
}

impl Raw {
    pub(crate) fn bytes(&self) -> [u8; NODE] {
        let mut bytes = [0; NODE];
        bytes[..2].copy_from_slice(&self.version.to_le_bytes());
        bytes[2..4].copy_from_slice(&[self.level, self.array.into()]);
        let words = [self.of, self.name, self.size as u32, 0, if self.aligned { ALIGNED } else { 0 }];
        bytes[4..].copy_from_slice(words.map(u32::to_le_bytes).as_flattened());
        bytes
    }
}

impl<'a> Stored<'a> {
    pub(crate) fn new(count: usize, nodes: &'a [u8], names: &'a [u8]) -> Stored<'a> {
        Stored { count, nodes, names }
    }

    pub(crate) fn read(c: &mut Cursor<'a>, format: u32) -> Result<Stored<'a>, Refused> {
        let (count, names) = (c.u32()? as usize, c.u32()? as usize);
        let width = if format >= HASHED { NODE_HASHED } else { NODE };
        Ok(Stored { count, nodes: c.take(count.checked_mul(width).ok_or(Refused::Short)?)?, names: c.take(names)? })
    }

    pub(crate) fn raw(&self) -> impl Iterator<Item = Raw> + 'a {
        // Later formats add 8 bytes to each.
        let nodes: &'a [u8] = self.nodes;
        nodes.chunks_exact((nodes.len() / self.count.max(1)).max(1)).map(|node| {
            let word = |at: usize| u32::from_le_bytes(*node[at..].first_chunk().expect("lies in the node"));
            Raw {
                version: word(0) as u16,
                level: node[2],
                array: node[3] & ARRAY != 0,
                of: word(4),
                name: word(8),
                size: word(12) as i32,
                aligned: word(20) & ALIGNED != 0,
            }
        })
    }

    // Reads what `write` added.
    pub(crate) fn saved(c: &mut Cursor<'a>) -> Result<Stored<'a>, Refused> {
        let format = c.u32()?;
        Stored::read(c, format)
    }

    // Adds the tree as a serialized file stores it, after a format that stores it so.
    pub(crate) fn write(&self, out: &mut Vec<u8>) {
        let format = if self.nodes.len() == self.count * NODE_HASHED { HASHED } else { HASHED - 1 };
        out.extend([format, self.count as u32, self.names.len() as u32].map(u32::to_le_bytes).concat());
        out.extend([self.nodes, self.names].concat());
    }
}
