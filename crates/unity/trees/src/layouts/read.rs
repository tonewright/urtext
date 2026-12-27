// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::HashSet;

use urtext_cursor::Refused;

use super::head::headed;
use super::line::{sizes, Line};
use super::NotLayouts;
use crate::tree::{Stored, Tree};
use crate::Kind;

// A layout whose every line has its size.
pub(super) struct Layout<'t> {
    pub(super) kind: Kind,
    pub(super) lines: Vec<Line<'t>>,
    // The number of each line in the text.
    at: Vec<usize>,
}

pub(super) fn layouts(text: &str) -> Result<Vec<Layout<'_>>, NotLayouts> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let stated = |line: &str| !matches!(line.trim_start().bytes().next(), None | Some(b'#'));
    let mut lines = text.lines().enumerate().map(|(at, line)| (at + 1, line)).filter(|(_, line)| stated(line)).peekable();
    let (mut all, mut kinds) = (Vec::new(), HashSet::new());
    while let Some((at, line)) = lines.next() {
        let (kind, class) = headed(line).ok_or(fail(at, "the first line of a layout"))?;
        if !kinds.insert(kind) {
            return Err(fail(at, "a second layout of one kind"));
        }
        let class = Line::class(class).ok_or(fail(at, "the name of a class"))?;
        let mut layout = Layout { kind, lines: vec![class], at: vec![at] };
        while let Some((at, line)) = lines.next_if(|(_, line)| line.starts_with(char::is_whitespace)) {
            layout.add(at, line)?;
        }
        all.push(layout.sized()?);
    }
    Ok(all)
}

fn fail(line: usize, why: &'static str) -> NotLayouts {
    NotLayouts { line, why: Refused::Malformed(why) }
}

impl<'t> Layout<'t> {
    fn add(&mut self, at: usize, text: &'t str) -> Result<(), NotLayouts> {
        let (level, field) = Line::indented(text);
        // A field lies in the line before it, or in one that this lies in.
        let holds = |level: &u8| self.lines.last().is_some_and(|last| *level <= last.level.saturating_add(1));
        let level = level.filter(holds).ok_or(fail(at, "the indentation of a field"))?;
        self.lines.push(Line::field(level, field).ok_or(fail(at, "a field"))?);
        self.at.push(at);
        Ok(())
    }

    fn sized(mut self) -> Result<Layout<'t>, NotLayouts> {
        let sizes = sizes(&self.lines);
        for ((line, implied), &at) in self.lines.iter_mut().zip(sizes).zip(&self.at) {
            line.size = Some(line.size.or(implied).ok_or(fail(at, "a type without fields or a size"))?);
        }
        Ok(self)
    }

    pub(super) fn tree(&self) -> Result<Tree, NotLayouts> {
        let (mut nodes, mut names) = (Vec::new(), Vec::new());
        for (line, &at) in self.lines.iter().zip(&self.at) {
            nodes.extend(line.raw(&mut names).ok_or(fail(at, "a field"))?.bytes());
        }
        Tree::read(&Stored::new(self.lines.len(), &nodes, &names)).map_err(|(n, why)| NotLayouts { line: self.at[n], why })
    }
}
