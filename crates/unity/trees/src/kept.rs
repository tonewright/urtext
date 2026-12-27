// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard};

use urtext_cursor::{Cursor, Refused};

use crate::hash::Hash128;
use crate::tree::{Stored, Tree};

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

impl Kind {
    pub(crate) const SIZE: usize = 4 + 1 + 16 + 16;

    /// Creates the kind of an object that has no script.
    pub fn new(class: i32, hash: Hash128) -> Kind {
        Kind { class, script: None, hash }
    }

    // Returns the kind as bytes to save.
    pub(crate) fn to_bytes(self) -> [u8; Kind::SIZE] {
        let mut bytes = [0; Kind::SIZE];
        bytes[..4].copy_from_slice(&self.class.to_le_bytes());
        bytes[4] = self.script.is_some().into();
        bytes[5..21].copy_from_slice(&self.script.unwrap_or_default().0);
        bytes[21..].copy_from_slice(&self.hash.0);
        bytes
    }

    pub(crate) fn from_bytes(bytes: &[u8; Kind::SIZE]) -> Kind {
        let (class, rest) = bytes.split_first_chunk().expect("holds 37 bytes");
        let hash = |at: usize| Hash128(*rest[at..].first_chunk().expect("holds 33 bytes more"));
        Kind { class: i32::from_le_bytes(*class), script: Some(hash(1)).filter(|_| rest[0] != 0), hash: hash(17) }
    }

    /// Returns the kind for an object of `script`.
    pub fn of_script(self, script: Hash128) -> Kind {
        Kind { script: Some(script), ..self }
    }
}

/// A note that no file's tree of a kind was kept when it was [looked up](Trees::look_up), and of the layout supplied for it, if
/// any. Save it with what was read by that layout, to tell later whether it would read the same.
#[doc(hidden)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Missed {
    kind: Kind,
    // The digest of the layout, or zeros if there was none.
    supplied: Hash128,
}

impl Missed {
    /// The number of bytes of a note that is saved.
    pub const SIZE: usize = Kind::SIZE + 16;

    /// Whether looking the kind up in `trees` would find the same.
    pub fn is_current(&self, trees: &Trees) -> bool {
        trees.look_up(&self.kind).1 == Some(*self)
    }

    /// Returns the note as bytes to save.
    pub fn to_bytes(&self) -> [u8; Missed::SIZE] {
        let mut bytes = [0; Missed::SIZE];
        bytes[..Kind::SIZE].copy_from_slice(&self.kind.to_bytes());
        bytes[Kind::SIZE..].copy_from_slice(&self.supplied.0);
        bytes
    }

    /// Returns the note that [`Missed::to_bytes`] gave.
    pub fn from_bytes(bytes: &[u8; Missed::SIZE]) -> Missed {
        let (kind, supplied) = bytes.split_first_chunk().expect("holds a kind");
        Missed { kind: Kind::from_bytes(kind), supplied: Hash128(*supplied.first_chunk().expect("holds a digest")) }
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
struct Held {
    kept: HashMap<Kind, Arc<Tree>>,
    // Those from no file of the game, which its files' own replace, each with its digest.
    supplied: HashMap<Kind, (Hash128, Arc<Tree>)>,
}

impl fmt::Debug for Trees {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Trees").field("len", &self.len()).finish_non_exhaustive()
    }
}

impl Trees {
    fn held(&self) -> RwLockReadGuard<'_, Held> {
        self.held.read().unwrap_or_else(PoisonError::into_inner)
    }

    /// Returns the tree of `kind`: that of a file, or else the one [supplied](Trees::supply).
    pub fn get(&self, kind: &Kind) -> Option<Arc<Tree>> {
        self.look_up(kind).0
    }

    /// Returns what [`Trees::get`] does, and a note if no file's tree of `kind` is kept.
    #[doc(hidden)]
    pub fn look_up(&self, kind: &Kind) -> (Option<Arc<Tree>>, Option<Missed>) {
        let held = self.held();
        if let Some(tree) = held.kept.get(kind) {
            return (Some(tree.clone()), None);
        }
        let supplied = held.supplied.get(kind);
        (supplied.map(|(_, tree)| tree.clone()), Some(Missed { kind: *kind, supplied: supplied.map_or(Hash128::default(), |(digest, _)| *digest) }))
    }

    /// Keeps a tree, unless one of its kind is kept already or the kind's hash is all zeros, as another file may write
    /// objects of that kind by another tree.
    pub fn keep(&self, kind: Kind, tree: &Arc<Tree>) {
        if kind.hash != Hash128::default() && !self.held().kept.contains_key(&kind) {
            self.write().kept.entry(kind).or_insert_with(|| tree.clone());
        }
    }

    // Returns every tree kept, in the order of their kinds.
    pub(crate) fn all(&self) -> Vec<(Kind, Arc<Tree>)> {
        let mut all: Vec<_> = self.held().kept.iter().map(|(kind, tree)| (*kind, tree.clone())).collect();
        all.sort_unstable_by_key(|(kind, _)| *kind);
        all
    }

    pub(crate) fn add(&self, trees: impl IntoIterator<Item = (Kind, Arc<Tree>)>) {
        // Digested before the lock is taken, as others may be waiting to read.
        let trees: Vec<_> = trees.into_iter().map(|(kind, tree)| (kind, (tree.digest(), tree))).collect();
        self.write().supplied.extend(trees);
    }

    fn write(&self) -> RwLockWriteGuard<'_, Held> {
        self.held.write().unwrap_or_else(PoisonError::into_inner)
    }

    /// Reads the tree of `kind` that a serialized file of version `format` holds, or returns the one kept if it is the
    /// same to the byte. The caller [keeps](Trees::keep) it once the rest of the file is accepted.
    #[doc(hidden)]
    pub fn read(&self, kind: &Kind, c: &mut Cursor, format: u32) -> Result<Arc<Tree>, Refused> {
        let stored = Stored::read(c, format)?;
        let kept = self.held().kept.get(kind).cloned();
        match kept.filter(|kept| kept.is_stored(&stored)) {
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
