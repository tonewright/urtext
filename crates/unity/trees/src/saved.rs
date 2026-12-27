// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::sync::Arc;

use urtext_cursor::{sealed, unsealed, Cursor, Refused};

use crate::tree::{Stored, Tree};
use crate::{Hash128, Kind, Trees};

const MARK: &[u8; 4] = b"UrTT";
const FORM: u32 = 1;

impl Trees {
    /// Returns every tree in a form for the host to save, so that a game can be read again without the files that hold its
    /// trees. The same trees give the same bytes.
    pub fn bytes(&self) -> Vec<u8> {
        let kept = self.held();
        let mut all: Vec<_> = kept.iter().collect();
        all.sort_unstable_by_key(|(kind, _)| **kind);
        sealed(MARK, FORM, |body| {
            body.extend((all.len() as u32).to_le_bytes());
            for (kind, tree) in all {
                kind.write(body);
                tree.stored().write(body);
            }
        })
    }

    /// Returns the trees that [`Trees::bytes`] gave. Fails if `bytes` are not those, or are of another version of Urtext.
    pub fn saved(bytes: &[u8]) -> Result<Trees, Refused> {
        let (mut c, trees) = (Cursor::new(unsealed(MARK, FORM, bytes)?.0), Trees::default());
        for _ in 0..c.count()? {
            trees.keep(Kind::read(&mut c)?, &Arc::new(Tree::of(&Stored::saved(&mut c)?)?));
        }
        if c.left() > 0 { Err(Refused::Malformed("the length of saved type trees")) } else { Ok(trees) }
    }
}

impl Kind {
    /// The number of bytes that [`Kind::write`] adds.
    #[doc(hidden)]
    pub const SIZE: usize = 4 + 1 + 16 + 16;

    /// Adds the kind to what Urtext saves.
    #[doc(hidden)]
    pub fn write(&self, out: &mut Vec<u8>) {
        out.extend(self.class.to_le_bytes());
        out.push(self.script.is_some().into());
        out.extend(self.script.unwrap_or_default().0);
        out.extend(self.hash.0);
    }

    /// Reads what [`Kind::write`] added.
    #[doc(hidden)]
    pub fn read(c: &mut Cursor) -> Result<Kind, Refused> {
        let (class, scripted, script, hash) = (c.i32()?, c.u8()? != 0, Hash128(c.array()?), Hash128(c.array()?));
        Ok(Kind { script: Some(script).filter(|_| scripted), ..Kind::new(class, hash) })
    }
}
