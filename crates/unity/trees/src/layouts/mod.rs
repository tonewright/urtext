// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

mod head;
mod line;
mod read;

use std::fmt::{self, Write};
use std::sync::Arc;

use urtext_cursor::Refused;

use crate::{Kind, Trees};
use line::Line;
use read::layouts;

// More than the type and the name of a field take on average.
const WORDS: usize = 256;

/// A type tree that [`Trees::supply`] read from a text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Supplied {
    /// The objects it is of.
    pub kind: Kind,
    /// Whether the tree has the kind's hash, which the engine makes of the type, name, size, version and padding of every field in
    /// order. The hash does not cover which field lies in which, so check the indentation yourself. `None` for a script, whose
    /// hash is of more than its tree.
    pub matches_hash: Option<bool>,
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
        let mut all = Vec::new();
        for layout in layouts(text)? {
            all.push((layout.kind, Arc::new(layout.tree()?)));
        }
        let supplied = all.iter().map(|(kind, tree)| Supplied { kind: *kind, matches_hash: kind.script.is_none().then(|| tree.hash() == kind.hash) }).collect();
        self.add(all);
        Ok(supplied)
    }

    /// Returns the tree of `kind` as the text that [`Trees::supply`] reads. `None` if there is no such tree, or if it is one that
    /// the text cannot state, such as one with a field without a name, or one whose names are far too long. The engine makes none like that.
    pub fn layout(&self, kind: &Kind) -> Option<String> {
        let tree = self.get(kind)?;
        let lines: Vec<_> = tree.stored().raw().enumerate().map(|(n, raw)| Line::new(&raw, tree.name_of(n), tree.type_of(n))).collect();
        // Many nodes of a damaged tree can have one long name, which would be written out for each.
        if lines.iter().map(Line::words).sum::<usize>() > lines.len() * WORDS {
            return None;
        }
        let mut text = format!("{kind} ");
        for (line, implied) in lines.iter().zip(line::sizes(&lines)) {
            _ = writeln!(text, "{}", line.without(implied));
        }
        let same = matches!(layouts(&text).as_deref(), Ok([again]) if again.kind == *kind && again.lines == lines);
        same.then_some(text)
    }
}
