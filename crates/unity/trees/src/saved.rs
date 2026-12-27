// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::sync::Arc;

use urtext_cursor::{sealed, unsealed, Cursor, Refused};

use crate::tree::{Stored, Tree};
use crate::{Kind, Trees};

const MARK: &[u8; 4] = b"UrTT";
const FORM: u32 = 1;

impl Trees {
    /// Returns every tree kept from a file in a form for the host to save, so that a game can be read again without the files
    /// that hold its trees. The same trees give the same bytes.
    pub fn bytes(&self) -> Vec<u8> {
        let held = self.held();
        let mut all: Vec<_> = held.kept.iter().collect();
        all.sort_unstable_by_key(|(kind, _)| **kind);
        sealed(MARK, FORM, |body| {
            body.extend((all.len() as u32).to_le_bytes());
            for (kind, tree) in all {
                body.extend(kind.to_bytes());
                tree.stored().write(body);
            }
        })
    }

    /// Returns the trees that [`Trees::bytes`] gave. Fails if `bytes` are not those, or are of another version of Urtext.
    pub fn saved(bytes: &[u8]) -> Result<Trees, Refused> {
        let (mut c, trees) = (Cursor::new(unsealed(MARK, FORM, bytes)?.0), Trees::default());
        for _ in 0..c.count()? {
            trees.keep(Kind::from_bytes(&c.array()?), &Arc::new(Tree::of(&Stored::saved(&mut c)?)?));
        }
        if c.left() > 0 { Err(Refused::Malformed("the length of saved type trees")) } else { Ok(trees) }
    }
}
