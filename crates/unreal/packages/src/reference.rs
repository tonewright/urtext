// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::borrow::Cow;

// How many outers of an object are followed: a file may make them name each other. Real ones have a few.
pub(crate) const DEEPEST: usize = 64;

/// A name as a package stores it: an index in its name map, and a number. The number is 0 if the name has none, and
/// otherwise one more than the number shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Name {
    pub(crate) index: u32,
    pub(crate) number: u32,
}

impl Name {
    /// Returns the name's index in the package's name map.
    pub fn index(self) -> usize {
        self.index as usize
    }

    /// Returns whether the name has a number, as `Hat_2` does.
    pub fn numbered(self) -> bool {
        self.number != 0
    }
}

/// An object that a package names by index: one that it imports, or one of its own exports.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Reference<'p> {
    /// An object of another package.
    #[non_exhaustive]
    Imported {
        /// The name of its class, or `None` if unknown. A container's package gives no class for the engine's own
        /// objects, except default objects, nor for an object of a package not given to [`Header::link`](crate::Header::link).
        class: Option<Cow<'p, str>>,
        /// The path of the package that holds it (`/Game/…/T_Hair_D`).
        package: Cow<'p, str>,
        /// Its name in that package.
        name: Cow<'p, str>,
    },
    /// The package's own export of this index in [`Header::exports`](crate::Header::exports).
    Exported(usize),
    /// An import of a container's package, stated only as a hash that nothing resolves. It lies in a package that
    /// [`Header::unlinked`](crate::Header::unlinked) lists, or that was linked but does not export it. Or it is one of the
    /// engine's own objects, and no [`Scripts`](crate::Scripts) that hold it were given. Or it is an
    /// [`Exported`](Reference::Exported) one of a package that a reader has left.
    Unlinked,
}

impl<'p> Reference<'p> {
    /// Names the object `name` of the package at `package`, of the class `class` if that is known.
    pub fn imported(class: Option<&'p str>, package: impl Into<Cow<'p, str>>, name: impl Into<Cow<'p, str>>) -> Reference<'p> {
        Reference::Imported { class: class.map(Cow::Borrowed), package: package.into(), name: name.into() }
    }

    /// Converts it to one that borrows nothing, which a caller can keep longer than the package.
    pub fn into_owned(self) -> Reference<'static> {
        let owned = |text: Cow<str>| Cow::Owned(text.into_owned());
        match self {
            Reference::Imported { class, package, name } => Reference::Imported { class: class.map(owned), package: owned(package), name: owned(name) },
            Reference::Exported(n) => Reference::Exported(n),
            Reference::Unlinked => Reference::Unlinked,
        }
    }
}
