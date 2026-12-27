// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard};

use urtext_cursor::{Cursor, Refused};

use crate::hash::Hash128;
use crate::tree::{Stored, Tree};

pub(crate) const SCRIPT: &str = "script";

/// What an object is and how it was written. Objects of one kind are stored by the same tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub struct Kind {
    /// The number of the engine's class: 28 for `Texture2D`, 43 for `Mesh`.
    pub class: i32,
    /// For an object of a script (`MonoBehaviour`), the hash of the script's name.
    pub script: Option<Hash128>,
    /// The hash of the type tree. All zeros if the file states none.
    pub hash: Hash128,
}

/// Writes the kind as a layout of it [begins](Trees::supply): `33 9d1630b1d7e3bc24abe46e5860a2a179`.
impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {:?}", self.class, self.hash)?;
        self.script.map_or(Ok(()), |script| write!(f, " {SCRIPT} {script:?}"))
    }
}

impl Kind {
    /// The number of bytes of a kind that is saved.
    #[doc(hidden)]
    pub const SIZE: usize = 4 + 1 + 16 + 16;

    /// Creates the kind of an object that has no script.
    pub fn new(class: i32, hash: Hash128) -> Kind {
        Kind { class, script: None, hash }
    }

    /// Returns the kind as bytes to save.
    #[doc(hidden)]
    pub fn to_bytes(&self) -> [u8; Kind::SIZE] {
        let mut bytes = [0; Kind::SIZE];
        bytes[..4].copy_from_slice(&self.class.to_le_bytes());
        bytes[4] = self.script.is_some().into();
        bytes[5..21].copy_from_slice(&self.script.unwrap_or_default().0);
        bytes[21..].copy_from_slice(&self.hash.0);
        bytes
    }

    /// Returns the kind that [`Kind::to_bytes`] gave.
    #[doc(hidden)]
    pub fn from_bytes(bytes: &[u8; Kind::SIZE]) -> Kind {
        let (class, rest) = bytes.split_first_chunk().expect("holds 37 bytes");
        let hash = |at: usize| Hash128(*rest[at..].first_chunk().expect("holds 33 bytes more"));
        Kind { class: i32::from_le_bytes(*class), script: Some(hash(1)).filter(|_| rest[0] != 0), hash: hash(17) }
    }

    /// Returns the kind for an object of `script`.
    pub fn of_script(self, script: Hash128) -> Kind {
        Kind { script: Some(script), ..self }
    }
}

/// The type trees of a game's files, each kept once, by its [`Kind`]. Threads can share it while they open files.
///
/// Many games strip the trees from most of their files. An object of such a file is read by the tree of the same kind
/// that another file of the game holds.
#[derive(Default)]
pub struct Trees {
    held: RwLock<Held>,
}

#[derive(Default)]
pub(crate) struct Held {
    pub(crate) kept: HashMap<Kind, Arc<Tree>>,
    // Those from no file of the game, which its files' own replace, each with its digest.
    supplied: HashMap<Kind, (Hash128, Arc<Tree>)>,
}

impl fmt::Debug for Trees {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Trees").field("len", &self.len()).finish_non_exhaustive()
    }
}

impl Trees {
    pub(crate) fn held(&self) -> RwLockReadGuard<'_, Held> {
        self.held.read().unwrap_or_else(PoisonError::into_inner)
    }

    /// Returns the tree of `kind`: that of a file, or else the one [supplied](Trees::supply).
    pub fn get(&self, kind: &Kind) -> Option<Arc<Tree>> {
        let held = self.held();
        held.kept.get(kind).or_else(|| held.supplied.get(kind).map(|(_, tree)| tree)).cloned()
    }

    /// Tells what [`Trees::get`] returns for a kind of which no file's tree is kept: the digest of the one supplied, or zeros
    /// if there is none. `None` if a file's is kept.
    #[doc(hidden)]
    pub fn instead(&self, kind: &Kind) -> Option<Hash128> {
        let held = self.held();
        if held.kept.contains_key(kind) { None } else { Some(held.supplied.get(kind).map_or(Hash128::default(), |(digest, _)| *digest)) }
    }

    /// Keeps a tree, unless one of its kind is kept already or the kind's hash is all zeros, as another file may write
    /// objects of that kind by another tree.
    pub fn keep(&self, kind: Kind, tree: &Arc<Tree>) {
        if kind.hash != Hash128::default() && !self.held().kept.contains_key(&kind) {
            self.write().kept.entry(kind).or_insert_with(|| tree.clone());
        }
    }

    pub(crate) fn add(&self, trees: impl IntoIterator<Item = (Kind, Arc<Tree>)>) {
        self.write().supplied.extend(trees.into_iter().map(|(kind, tree)| (kind, (tree.digest(), tree))));
    }

    fn write(&self) -> RwLockWriteGuard<'_, Held> {
        self.held.write().unwrap_or_else(PoisonError::into_inner)
    }

    /// Reads the tree of `kind` that a serialized file of version `format` holds, or returns the one kept if it is the
    /// same to the byte. The caller [keeps](Trees::keep) it once the rest of the file is accepted.
    #[doc(hidden)]
    pub fn read(&self, kind: &Kind, c: &mut Cursor, format: u32) -> Result<Arc<Tree>, Refused> {
        let stored = Stored::read(c, format)?;
        match self.get(kind).filter(|kept| kept.is_stored(&stored)) {
            Some(kept) => Ok(kept),
            None => Tree::of(&stored).map(Arc::new),
        }
    }

    /// The number of trees kept, without those supplied.
    pub fn len(&self) -> usize {
        self.held().kept.len()
    }

    /// Whether no tree is kept.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}
