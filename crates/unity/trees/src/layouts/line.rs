// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt;
use std::str::FromStr;

use crate::tree::{plain_size, Raw};

const INDENT: &str = "  ";
const ARRAY: &str = "Array";
// The name of every tree's first node, which its line leaves out.
const BASE: &str = "Base";

// A line of a layout, which states a node of the tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Line<'t> {
    pub(super) level: u8,
    name: &'t str,
    of: &'t str,
    // Negative if its values differ in size, and `None` where the line leaves it to be implied.
    pub(super) size: Option<i32>,
    version: u16,
    array: bool,
    aligned: bool,
}

impl<'t> Line<'t> {
    pub(super) fn new(raw: &Raw, name: &'t str, of: &'t str) -> Line<'t> {
        Line { level: raw.level, name, of, size: Some(raw.size), version: raw.version, array: raw.array, aligned: raw.aligned }
    }

    // Reads what follows the hashes in a layout's first line.
    pub(super) fn class(text: &'t str) -> Option<Line<'t>> {
        Line::typed(0, BASE, text)
    }

    // Reads the line of a field after its indentation.
    pub(super) fn field(level: u8, text: &'t str) -> Option<Line<'t>> {
        let (name, of) = text.split_once(": ")?;
        Line::typed(level, name, of)
    }

    fn typed(level: u8, name: &'t str, text: &'t str) -> Option<Line<'t>> {
        let mut words = text.split(", ");
        let of = words.next()?;
        let (mut size, mut version, mut array, mut aligned) = (None, None, None, None);
        for word in words {
            let again = match word.split_once(' ') {
                None if word == "aligned" => aligned.replace(true).is_some(),
                None if word == "array" => array.replace(true).is_some(),
                Some(("size", stated)) => size.replace(number(stated).filter(|&size| size >= -1)?).is_some(),
                Some(("version", stated)) => version.replace(number(stated)?).is_some(),
                _ => return None,
            };
            if again {
                return None;
            }
        }
        let is_word = |word: &str| !word.is_empty() && word.trim() == word && !word.contains(char::is_control);
        let line = Line { level, name, of, size, version: version.unwrap_or(1), array: array.is_some() || of == ARRAY, aligned: aligned.is_some() };
        Some(line).filter(|_| is_word(name) && is_word(of))
    }

    // How many bytes its type and its name take.
    pub(super) fn words(&self) -> usize {
        self.of.len() + self.name.len()
    }

    // Returns the line without its size if that is the one implied.
    pub(super) fn without(self, implied: Option<i32>) -> Line<'t> {
        Line { size: self.size.filter(|_| self.size != implied), ..self }
    }

    // Splits a line into the level of its indentation, or `None` if that is of no level, and what follows it.
    pub(super) fn indented(text: &str) -> (Option<u8>, &str) {
        let field = text.trim_start();
        let indent = &text[..text.len() - field.len()];
        let level = indent.len() / INDENT.len();
        (level.try_into().ok().filter(|_| indent == INDENT.repeat(level)), field)
    }

    // Returns the node that the line states, and adds its type and its name to the tree's `names`. `None` if the line has no
    // size, or if the names are of more than 4 GB.
    pub(super) fn raw(&self, names: &mut Vec<u8>) -> Option<Raw> {
        let mut add = |word: &str| {
            let at = u32::try_from(names.len()).ok();
            names.extend(word.bytes().chain([0]));
            at
        };
        let (of, name) = (add(self.of)?, add(self.name)?);
        Some(Raw { of, name, version: self.version, level: self.level, array: self.array, size: self.size?, aligned: self.aligned })
    }
}

impl fmt::Display for Line<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.level > 0 {
            write!(f, "{}{}: ", INDENT.repeat(self.level.into()), self.name)?;
        }
        f.write_str(self.of)?;
        self.size.map_or(Ok(()), |size| write!(f, ", size {size}"))?;
        if self.version != 1 {
            write!(f, ", version {}", self.version)?;
        }
        f.write_str(if self.array && self.of != ARRAY { ", array" } else { "" })?;
        f.write_str(if self.aligned { ", aligned" } else { "" })
    }
}

// Reads a number that is written as this crate writes it, without a `+` or zeros before it.
pub(super) fn number<T: FromStr + ToString>(text: &str) -> Option<T> {
    text.parse().ok().filter(|number: &T| number.to_string() == text)
}

// Returns the size that each line implies: that of a number by its type, and that of any other by its fields. `None` if it
// has neither.
pub(super) fn sizes(lines: &[Line]) -> Vec<Option<i32>> {
    // For each level, the sum of the sizes at it since the last line above.
    let (mut sizes, mut open) = (vec![None; lines.len()], Vec::<Option<i32>>::new());
    for (n, line) in lines.iter().enumerate().rev() {
        let level = usize::from(line.level);
        let fields = open.get(level + 1).copied().flatten();
        sizes[n] = if line.array { Some(-1) } else { fields.or_else(|| plain_size(line.of)) };
        let size = line.size.or(sizes[n]).unwrap_or(-1);
        open.resize(level + 1, None);
        open[level] = Some(open[level].map_or(size, |sum| if sum < 0 || size < 0 { -1 } else { sum.saturating_add(size) }));
    }
    sizes
}
