// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt;
use crate::linked::Links;
use crate::versions::Versions;
use crate::Departures;
use std::borrow::Cow;
use std::sync::OnceLock;
use urtext_cursor::{Cursor, Refused};
use urtext_mappings::Mappings;
use urtext_ids::PackageId;
use urtext_names::one_name;

pub(crate) const UNVERSIONED: u32 = 0x2000;
const CLASS_DEFAULT: u32 = 0x10;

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

/// An object that a package holds: its class, its name, and where its serialized bytes lie.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Export {
    pub(crate) class: Option<Import>,
    pub(crate) outer: Option<u32>,
    /// The object's name. [`Header::spelled`] gives its text.
    pub name: Name,
    pub(crate) flags: u32,
    pub(crate) start: u64,
    pub(crate) len: u64,
    // The offset the cook wrote it at, which offsets inside it may count from.
    pub(crate) cooked: u64,
    // The hash that other packages of a container import it by, or 0.
    pub(crate) public: u64,
}

impl Export {
    /// Returns whether this is the default object of its class, which no asset reader reads.
    pub fn is_default(&self) -> bool {
        self.flags & CLASS_DEFAULT != 0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Import {
    Listed { class: Name, outer: i32, name: Name },
    // An object as a container's package names it (`FPackageObjectIndex`).
    Apart(u64),
}

/// An object that a package names by index: one that it imports, or one of its own exports.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Reference<'p> {
    /// An object of another package.
    #[non_exhaustive]
    Imported {
        /// The name of its class, or `None` if unknown. A container's package gives no class for the engine's own
        /// objects, except default objects, nor for an object of a package not given to [`Header::link`].
        class: Option<Cow<'p, str>>,
        /// The path of the package that holds it (`/Game/…/T_Hair_D`).
        package: Cow<'p, str>,
        /// Its name in that package.
        name: Cow<'p, str>,
    },
    /// The package's own export of this index in [`Header::exports`].
    Exported(usize),
    /// An import of a container's package, stated only as a hash that nothing resolves. It lies in a package that
    /// [`Header::unlinked`] lists, or that was linked but does not export it. Or it is one of the engine's own objects,
    /// and no [`Scripts`](crate::Scripts) that hold it were given. Or [`Material::inherit`](crate::Material::inherit)
    /// took it from another package.
    Unlinked,
}

impl Reference<'_> {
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

/// The header of a cooked package: its names, imports and exports. It is a `.uasset`, or the start of a container's
/// package. Together with the bytes of its objects it makes a [`Package`](crate::Package).
pub struct Header<'a> {
    pub(crate) path: Option<Cow<'a, str>>,
    pub(crate) names: Vec<Cow<'a, str>>,
    pub(crate) imports: Vec<Import>,
    pub(crate) exports: Vec<Export>,
    pub(crate) header: u64,
    pub(crate) bulk_start: i64,
    pub(crate) unversioned: bool,
    pub(crate) versions: Versions,
    // Whether the header lists soft object paths, which its objects then name by index.
    pub(crate) paths_listed: bool,
    pub(crate) links: Option<Links<'a>>,
    pub(crate) resources: Vec<Resource>,
    pub(crate) departures: &'a Departures,
    pub(crate) mappings: Option<&'a Mappings>,
    // Whether the name map holds `Departures::longer_sections`.
    pub(crate) longer: OnceLock<bool>,
}

impl fmt::Debug for Header<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Header").field("path", &self.path).field("exports", &self.exports.len()).field("unversioned", &self.unversioned).finish_non_exhaustive()
    }
}

// A payload that the package's header lists.
pub(crate) struct Resource {
    pub(crate) offset: u64,
    pub(crate) len: u64,
    pub(crate) flags: u32,
    pub(crate) file: u8,
}

// How many outers of an object are followed: a file may make them name each other. Real ones have a few.
pub(crate) const DEEPEST: usize = 64;

impl<'a> Header<'a> {
    /// Adds the game's mappings, which reading properties needs if the package stores no property names, as in most
    /// games of Unreal 5. Without them, that reading fails with [`Refused::NoLayouts`]. If several engine versions
    /// fit the package, the one the mappings state is taken if it is among them.
    pub fn with_mappings(self, mappings: &'a Mappings) -> Header<'a> {
        let versions = mappings.version().map_or(self.versions, |told| self.versions.narrowed(told..=told));
        Header { mappings: Some(mappings), versions, ..self }
    }

    /// Returns whether the package stores no property names, so that reading them needs [`Header::with_mappings`].
    pub fn unversioned(&self) -> bool {
        self.unversioned
    }

    /// Returns the objects the package exports.
    pub fn exports(&self) -> &[Export] {
        &self.exports
    }

    /// Returns the first export whose class is one of `classes`, leaving out class default objects. With the `CLASSES`
    /// of an asset type, it tells whether the package holds such an asset before any object is read.
    pub fn exported(&self, classes: &[&str]) -> Option<&Export> {
        self.exports.iter().find(|export| self.is_a(export, classes))
    }

    /// Returns whether `export` is of one of `classes`, ignoring case, and is not a class default object.
    pub fn is_a(&self, export: &Export, classes: &[&str]) -> bool {
        !export.is_default() && self.class(export).is_some_and(|named| classes.iter().any(|class| one_name(named, class)))
    }

    /// Returns the name of the class of `export`, or `None` if the package does not import it or cannot resolve it.
    pub fn class(&self, export: &Export) -> Option<&str> {
        match export.class? {
            Import::Listed { name, .. } => Some(self.text(name)),
            Import::Apart(object) => self.links.as_ref()?.name(object),
        }
    }

    /// Returns the class name of `export` as an entry of the name map, so that a caller can look a class up once for
    /// each name. Returns `None` for a container's package, which stores a hash instead.
    pub fn class_name(&self, export: &Export) -> Option<Name> {
        match export.class? {
            Import::Listed { name, .. } => Some(name),
            Import::Apart(_) => None,
        }
    }

    /// Returns the number of entries in the name map.
    pub fn name_count(&self) -> usize {
        self.names.len()
    }

    /// Returns the texts of the name map, in order.
    pub fn name_texts(&self) -> impl Iterator<Item = &str> {
        self.names.iter().map(|text| &**text)
    }

    /// Returns the index of the export that `export` lies in, or `None` if it lies in the package itself. The index is
    /// not checked, and may be past the last export.
    pub fn outer(&self, export: &Export) -> Option<usize> {
        export.outer.map(|n| n as usize)
    }

    /// Returns the object that `index` names, as a property or a map stores it (`FPackageIndex`): an export if
    /// positive, an import if negative. Returns `None` for 0, an index the package does not hold, or an import that is
    /// itself a package.
    pub fn reference(&self, index: i32) -> Option<Reference<'_>> {
        if index > 0 {
            let n = index as usize - 1;
            return (n < self.exports.len()).then_some(Reference::Exported(n));
        }
        let (class, name, mut outer) = match *self.imports.get(place(index)?)? {
            Import::Listed { class, outer, name } => (class, name, outer),
            Import::Apart(object) => return self.links.as_ref()?.reference(object),
        };
        for _ in 0..DEEPEST {
            let Import::Listed { outer: next, name: held, .. } = *self.imports.get(place(outer)?)? else { return None };
            if next == 0 {
                return Some(Reference::Imported { class: Some(self.spelled(class)), package: self.spelled(held), name: self.spelled(name) });
            }
            outer = next;
        }
        None
    }

    /// Returns the objects the package imports, in the order it lists them, without the packages among them.
    pub fn imports(&self) -> impl Iterator<Item = Reference<'_>> + '_ {
        (0..self.imports.len() as i32).filter_map(|n| self.reference(-n - 1))
    }

    /// Returns the paths of the packages that this one imports from, in the order it lists them. A container's package
    /// cooked before 5.3 states only ids, so one of [`Header::unlinked`] is missing until it is given to
    /// [`Header::link`].
    pub fn packages(&self) -> impl Iterator<Item = Cow<'_, str>> + '_ {
        let listed = self.imports.iter().filter_map(|import| match *import {
            Import::Listed { outer: 0, name, .. } => Some(self.spelled(name)),
            Import::Listed { .. } => None,
            Import::Apart(object) => self.links.as_ref()?.script_package(object).map(Cow::Borrowed),
        });
        listed.chain(self.links.iter().flat_map(|links| links.paths()).map(Cow::Borrowed))
    }

    /// Returns the ids of the packages that a container's package imports from and that were not given to
    /// [`Header::link`]. Empty for a `.uasset`, which states what it imports itself.
    pub fn unlinked(&self) -> Vec<PackageId> {
        self.links.as_ref().map_or_else(Vec::new, Links::unlinked)
    }

    /// Resolves what this package imports from the package `id`, whose header is `held`. Does nothing for a
    /// package that it does not import from.
    pub fn link(&mut self, id: PackageId, held: &Header) {
        let Some(mut links) = self.links.take() else { return };
        links.link(id, held, self.hashes());
        self.links = Some(links);
    }

    pub(crate) fn hashes(&self) -> impl Iterator<Item = u64> + '_ {
        let imports = self.imports.iter().chain(self.exports.iter().filter_map(|export| export.class.as_ref()));
        imports.filter_map(|import| if let Import::Apart(object) = import { Some(*object) } else { None })
    }

    /// Returns the path the engine names the package by. `None` for a `.uasset` of Unreal 4, which does not state it.
    pub fn path(&self) -> Option<&str> {
        self.path.as_deref()
    }

    /// Returns the paths of the packages that hold the imported objects of the class `class`, one for each object. An
    /// object of unknown class is left out, so link a container's package first ([`Header::link`]).
    pub fn imported_of(&self, class: &str) -> Vec<Cow<'_, str>> {
        let imported = |reference| match reference {
            Reference::Imported { class: Some(held), package, .. } if one_name(&held, class) => Some(package),
            _ => None,
        };
        self.imports().filter_map(imported).collect()
    }

    /// Returns the text of `name` without its number.
    pub fn text(&self, name: Name) -> &str {
        self.names.get(name.index as usize).map_or("", |text| text)
    }

    /// Returns `name` as the engine spells it, with its number if it has one (`Hat_2`).
    pub fn spelled(&self, name: Name) -> Cow<'_, str> {
        spell(self.text(name), name.number)
    }

    /// Returns whether `name` is `text` without a number, ignoring case as the engine does.
    pub fn is(&self, name: Name, text: &str) -> bool {
        name.number == 0 && one_name(self.text(name), text)
    }

    // Exports that overlap are refused: a reader takes each in turn, and would read the same bytes for every one.
    pub(crate) fn apart(self) -> Result<Header<'a>, Refused> {
        let mut places: Vec<(u64, u64)> = self.exports.iter().filter(|export| export.len != 0 && export.start != u64::MAX).map(|export| (export.start, export.len)).collect();
        places.sort_unstable();
        match places.windows(2).any(|pair| pair[0].0.saturating_add(pair[0].1) > pair[1].0) {
            true => Err(Refused::Malformed("the place of an object that overlaps another")),
            false => Ok(self),
        }
    }

    pub(crate) fn data<'b>(&self, export: &Export, uexp: &'b [u8]) -> Result<&'b [u8], Refused> {
        uexp.get(self.range(export)?).ok_or(Refused::Short)
    }

    pub(crate) fn longer_sections(&self) -> bool {
        *self.longer.get_or_init(|| self.departures.longer_sections.as_deref().is_some_and(|mark| self.names.iter().any(|name| one_name(name, mark))))
    }

    fn range(&self, export: &Export) -> Result<std::ops::Range<usize>, Refused> {
        let end = export.start.checked_add(export.len).ok_or(Refused::Malformed("an export's place"))?;
        Ok(usize::try_from(export.start).map_err(|_| Refused::Short)?..usize::try_from(end).map_err(|_| Refused::Short)?)
    }

    pub(crate) fn name(&self, c: &mut Cursor) -> Result<Name, Refused> {
        let name = Name { index: c.u32()?, number: c.u32()? };
        match (name.index as usize) < self.names.len() {
            true => Ok(name),
            false => Err(Refused::Malformed("a name")),
        }
    }

    pub(crate) fn payload(&self, n: i32) -> bool {
        usize::try_from(n).is_ok_and(|n| n < self.resources.len())
    }

    // Converts an offset in the cooked package to one in the `.uexp`. A container's package, or one whose header lists
    // its payloads, states no such offset.
    pub(crate) fn in_uexp(&self, offset: u64) -> Option<u64> {
        offset.checked_sub(self.header).filter(|_| self.links.is_none() && self.resources.is_empty())
    }

    // Unreal 5 writes a real as eight bytes, and Unreal 4 as four.
    pub(crate) fn real(&self, c: &mut Cursor) -> Result<f32, Refused> {
        if self.versions.five() { Ok(f64::from_bits(c.u64()?) as f32) } else { c.f32() }
    }

    // What follows a material's properties is known for Unreal 4 only.
    pub(crate) fn four(&self) -> Result<(), Refused> {
        if self.versions.five() { Err(Refused::Version(self.versions.oldest().unsigned_abs())) } else { Ok(()) }
    }

    // An animation is stored in another way in each of the releases around 4.26 and 4.27.
    pub(crate) fn last_four(&self) -> Result<(), Refused> {
        if self.versions == Versions::LAST_FOUR { Ok(()) } else { Err(Refused::Version(self.versions.oldest().unsigned_abs())) }
    }
}

pub(crate) fn place(index: i32) -> Option<usize> {
    usize::try_from(-i64::from(index) - 1).ok()
}

pub(crate) fn spell(text: &str, number: u32) -> Cow<'_, str> {
    match number {
        0 => text.into(),
        n => [text, "_", &(n - 1).to_string()].concat().into(),
    }
}
