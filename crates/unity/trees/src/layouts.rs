// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::HashSet;
use std::fmt::{self, Write};
use std::sync::Arc;

use urtext_cursor::Refused;

use crate::hash::Hash128;
use crate::kept::SCRIPT;
use crate::tree::{plain_size, Raw, Stored, Tree};
use crate::{Kind, Trees};

const INDENT: &str = "  ";
const ARRAY: &str = "Array";
// The name of every tree's first node.
const BASE: &str = "Base";

/// A type tree that [`Trees::supply`] read from a text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Supplied {
    /// The objects it is of.
    pub kind: Kind,
    /// Whether it has the kind's hash, which the engine makes of the type, name, size, version and padding of every field in
    /// order. The hash does not cover which field lies in which, so check the indentation yourself. A script's never has it.
    pub proved: bool,
}

/// The error for a text that does not hold layouts.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct NotLayouts {
    /// The number of the line at fault, from 1.
    pub line: usize,
    /// What is wrong with it.
    pub why: Refused,
}

impl fmt::Display for NotLayouts {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {} of the layouts: {}", self.line, self.why)
    }
}

impl std::error::Error for NotLayouts {}

impl Trees {
    /// Adds the type trees in a text, for objects whose own no file of the game holds. A tree in a file of the game comes
    /// before one supplied.
    ///
    /// ```text
    /// # A mesh in a scene.
    /// 33 9d1630b1d7e3bc24abe46e5860a2a179 MeshFilter
    ///   m_GameObject: PPtr<GameObject>
    ///     m_FileID: int
    ///     m_PathID: SInt64
    ///   m_Mesh: PPtr<Mesh>
    ///     m_FileID: int
    ///     m_PathID: SInt64
    /// ```
    ///
    /// A layout begins with the class's number, the hash that the game's files state for it, for a script `script` and its
    /// hash, and the class's name. Each field follows in a line of its own, indented by two spaces more than what holds it: its
    /// name and its type, and then, after commas, `size 12` for a type without fields that is no number, `version 2` if not 1,
    /// `array` for one whose type is not `Array`, and `aligned` if padding follows the value.
    ///
    /// The layouts are not [saved](Trees::bytes) with the other trees, so supply them each time. Adds none of them if one is
    /// not a layout, or if two are of one kind.
    pub fn supply(&self, text: &str) -> Result<Vec<Supplied>, NotLayouts> {
        let all = layouts(text)?;
        let supplied = all.iter().map(|(kind, tree)| Supplied { kind: *kind, proved: tree.hash() == kind.hash }).collect();
        self.add(all.into_iter().map(|(kind, tree)| (kind, Arc::new(tree))));
        Ok(supplied)
    }

    /// Returns the tree of `kind` as the text that [`Trees::supply`] reads. `None` if there is no such tree, or if it is one that
    /// the text cannot state, such as one with a field without a name. The engine makes none like that.
    pub fn layout(&self, kind: &Kind) -> Option<String> {
        let tree = self.get(kind)?;
        let mut out = format!("{kind} ");
        let nodes: Vec<_> = tree.stored().raw().collect();
        let sizes = sizes(&nodes, |n| tree.type_of(n));
        for (n, raw) in nodes.iter().enumerate() {
            let of = tree.type_of(n);
            if n > 0 {
                _ = write!(out, "{:1$}{2}: ", "", usize::from(raw.level) * INDENT.len(), tree.name_of(n));
            }
            out.push_str(of);
            if sizes[n] != Some(raw.size) {
                _ = write!(out, ", size {}", raw.size);
            }
            if raw.version != 1 {
                _ = write!(out, ", version {}", raw.version);
            }
            for (said, option) in [(raw.array && of != ARRAY, ", array"), (raw.aligned, ", aligned")] {
                out.push_str(if said { option } else { "" });
            }
            out.push('\n');
        }
        Some(out).filter(|text| matches!(layouts(text).as_deref(), Ok([(read, again)]) if read == kind && again.is_same(&tree)))
    }
}

fn layouts(text: &str) -> Result<Vec<(Kind, Tree)>, NotLayouts> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let stated = |line: &str| !matches!(line.trim_start().bytes().next(), None | Some(b'#'));
    let mut lines = text.lines().enumerate().map(|(at, line)| (at + 1, line)).filter(|(_, line)| stated(line)).peekable();
    let (mut all, mut kinds) = (Vec::new(), HashSet::new());
    while let Some((at, line)) = lines.next() {
        let fail = |line, why| NotLayouts { line, why: Refused::Malformed(why) };
        let (kind, class) = headed(line).ok_or(fail(at, "the first line of a layout"))?;
        if !kinds.insert(kind) {
            return Err(fail(at, "a second layout of one kind"));
        }
        let mut written = Written::default();
        written.add(at, 0, BASE, class).ok_or(fail(at, "the name of a class"))?;
        while let Some((at, line)) = lines.next_if(|(_, line)| line.starts_with(char::is_whitespace)) {
            let field = line.trim_start();
            let level = (line.len() - field.len()) / INDENT.len();
            if line[..line.len() - field.len()] != INDENT.repeat(level) || level > written.deepest() {
                return Err(fail(at, "the indentation of a field"));
            }
            field.split_once(": ").and_then(|(name, of)| written.add(at, level, name, of)).ok_or(fail(at, "a field"))?;
        }
        all.push((kind, written.tree()?));
    }
    Ok(all)
}

// Reads the first line of a layout, and returns what follows the hashes.
fn headed(line: &str) -> Option<(Kind, &str)> {
    let (class, rest) = line.split_once(' ')?;
    let (hash, rest) = rest.split_once(' ')?;
    let kind = Kind::new(class.parse().ok()?, hashed(hash)?);
    if kind.hash == Hash128::default() {
        return None;
    }
    let Some((SCRIPT, script)) = rest.split_once(' ') else { return Some((kind, rest)) };
    let (script, rest) = script.split_once(' ')?;
    Some((kind.of_script(hashed(script)?), rest))
}

fn hashed(digits: &str) -> Option<Hash128> {
    let value = u128::from_str_radix(digits, 16).ok()?;
    Some(Hash128(value.to_be_bytes())).filter(|hash| format!("{hash:?}").eq_ignore_ascii_case(digits))
}

// Returns the size of each node: that of a number by its type, and that of any other by its fields. `None` if it has neither.
fn sizes<'t>(nodes: &[Raw], type_of: impl Fn(usize) -> &'t str) -> Vec<Option<i32>> {
    // For each level, the sum of the sizes at it since the last node above.
    let (mut sizes, mut open) = (vec![None; nodes.len()], Vec::<Option<i32>>::new());
    for (n, raw) in nodes.iter().enumerate().rev() {
        let level = usize::from(raw.level);
        let fields = open.get(level + 1).copied().flatten();
        open.truncate(level + 1);
        sizes[n] = match fields {
            _ if raw.array => Some(-1),
            None => plain_size(type_of(n)),
            fields => fields,
        };
        let size = if raw.size != UNSTATED { raw.size } else { sizes[n].unwrap_or(-1) };
        open.resize(level + 1, None);
        open[level] = Some(open[level].map_or(size, |sum| if sum < 0 || size < 0 { -1 } else { sum.saturating_add(size) }));
    }
    sizes
}

const UNSTATED: i32 = i32::MIN;

// A tree while its lines are read.
#[derive(Default)]
struct Written<'t> {
    // The line of each node.
    lines: Vec<usize>,
    nodes: Vec<Raw>,
    types: Vec<&'t str>,
    names: Vec<u8>,
}

impl<'t> Written<'t> {
    // The level that a field of the last node has.
    fn deepest(&self) -> usize {
        self.nodes.last().map_or(0, |raw| usize::from(raw.level) + 1)
    }

    fn add(&mut self, line: usize, level: usize, name: &str, of: &'t str) -> Option<()> {
        let mut words = of.split(", ");
        let of = words.next()?;
        let (mut size, mut version, mut array, mut aligned) = (None, None, None, None);
        for word in words {
            let again = match word.split_once(' ') {
                None if word == "aligned" => aligned.replace(true).is_some(),
                None if word == "array" => array.replace(true).is_some(),
                Some(("size", stated)) => size.replace(stated.parse().ok().filter(|&size| size >= -1)?).is_some(),
                Some(("version", stated)) => version.replace(stated.parse().ok()?).is_some(),
                _ => return None,
            };
            if again {
                return None;
            }
        }
        let (of_at, name_at) = (self.name(of)?, self.name(name)?);
        self.nodes.push(Raw {
            version: version.unwrap_or(1),
            level: level.try_into().ok()?,
            array: array.is_some() || of == ARRAY,
            of: of_at,
            name: name_at,
            size: size.unwrap_or(UNSTATED),
            aligned: aligned.is_some(),
        });
        self.types.push(of);
        self.lines.push(line);
        Some(())
    }

    fn name(&mut self, name: &str) -> Option<u32> {
        let held = !name.is_empty() && name.trim() == name && !name.contains(char::is_control);
        let at = u32::try_from(self.names.len()).ok().filter(|_| held)?;
        self.names.extend(name.bytes().chain([0]));
        Some(at)
    }

    fn tree(mut self) -> Result<Tree, NotLayouts> {
        let sizes = sizes(&self.nodes, |n| self.types[n]);
        for ((raw, size), &line) in self.nodes.iter_mut().zip(sizes).zip(&self.lines) {
            if raw.size == UNSTATED {
                raw.size = size.ok_or(NotLayouts { line, why: Refused::Malformed("a type without fields or a size") })?;
            }
        }
        let nodes: Vec<u8> = self.nodes.iter().flat_map(Raw::bytes).collect();
        Tree::read(&Stored::new(self.nodes.len(), &nodes, &self.names)).map_err(|(n, why)| NotLayouts { line: self.lines[n], why })
    }
}
