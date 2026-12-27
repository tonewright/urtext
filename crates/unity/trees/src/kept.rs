// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, PoisonError, RwLock, RwLockReadGuard};

use urtext_cursor::{Cursor, Refused};

use crate::tree::{Stored, Tree};

/// Sixteen bytes by which the engine tells type trees, or scripts, apart.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Hash128(pub [u8; 16]);

impl fmt::Debug for Hash128 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.iter().try_for_each(|byte| write!(f, "{byte:02x}"))
    }
}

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
    kept: RwLock<HashMap<Kind, Arc<Tree>>>,
}

impl fmt::Debug for Trees {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Trees").field("len", &self.len()).finish_non_exhaustive()
    }
}

impl Trees {
    pub(crate) fn held(&self) -> RwLockReadGuard<'_, HashMap<Kind, Arc<Tree>>> {
        self.kept.read().unwrap_or_else(PoisonError::into_inner)
    }

    /// Returns the tree of `kind`.
    pub fn get(&self, kind: &Kind) -> Option<Arc<Tree>> {
        self.held().get(kind).cloned()
    }

    /// Keeps a tree, unless one of its kind is kept already or the kind's hash is all zeros, as another file may write
    /// objects of that kind by another tree.
    pub fn keep(&self, kind: Kind, tree: &Arc<Tree>) {
        if kind.hash != Hash128::default() && self.get(&kind).is_none() {
            self.kept.write().unwrap_or_else(PoisonError::into_inner).entry(kind).or_insert_with(|| tree.clone());
        }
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

    /// The number of trees kept.
    pub fn len(&self) -> usize {
        self.held().len()
    }

    /// Whether no tree is kept.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}
