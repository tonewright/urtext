// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::bundle;
use crate::linked::Links;
use crate::Departures;
use std::borrow::Cow;
use urtext_cursor::{Cursor, Refused};
use urtext_mappings::Mappings;
use urtext_ids::PackageId;
use urtext_names::one_name;

pub(crate) const UNVERSIONED: u32 = 0x2000;
const CLASS_DEFAULT: u32 = 0x10;

/// A name as a package stores it: an entry of its name map and a number, written after it less one where not zero.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Name {
    pub(crate) index: u32,
    pub(crate) number: u32,
}

impl Name {
    /// Its entry in its package's name map.
    pub fn index(self) -> usize {
        self.index as usize
    }

    /// Whether a number is written after its entry's text.
    pub fn numbered(self) -> bool {
        self.number != 0
    }
}

/// An object a package holds: its class, its name, and where its serialized bytes lie.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Export {
    pub(crate) class: Option<Import>,
    pub(crate) outer: Option<u32>,
    /// Its name.
    pub name: Name,
    pub(crate) flags: u32,
    pub(crate) start: u64,
    pub(crate) len: u64,
    // Where the cook wrote it, which places inside it are counted from.
    pub(crate) cooked: u64,
    // What a container's other packages import it by.
    pub(crate) public: u64,
}

impl Export {
    /// Whether it is its class's default object, which holds no data of its own.
    pub fn is_default(&self) -> bool {
        self.flags & CLASS_DEFAULT != 0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Import {
    Listed { class: Name, outer: i32, name: Name },
    // As a container's package writes an object that is not its own.
    Apart(u64),
}

/// An object a package names by its index: one it imports, by its class and the path and name it has in the package
/// holding it, or one of its own exports, by its number.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Reference<'p> {
    /// Imported from the package the engine names `package` (`/Game/…/T_Hair_D`).
    #[non_exhaustive]
    Imported {
        /// Its class's name; none for one of the engine's own objects a container's package imports, and for one of a
        /// package not given to [`Package::link`].
        class: Option<Cow<'p, str>>,
        /// The path of the package holding it.
        package: Cow<'p, str>,
        /// Its own name there.
        name: Cow<'p, str>,
    },
    /// Its own export of this number.
    Exported(usize),
    /// Imported by a hash alone, as a container's package imports, that nothing given to it answers: from a package
    /// [`Package::unlinked`] lists, or that was linked and does not export it; or of the engine's own objects where no
    /// [`Scripts`](crate::Scripts) were given or they do not hold it.
    Unlinked,
}

impl Reference<'_> {
    /// It, on its own: what a caller keeps once its package is gone.
    pub fn into_owned(self) -> Reference<'static> {
        let owned = |text: Cow<str>| Cow::Owned(text.into_owned());
        match self {
            Reference::Imported { class, package, name } => Reference::Imported { class: class.map(owned), package: owned(package), name: owned(name) },
            Reference::Exported(n) => Reference::Exported(n),
            Reference::Unlinked => Reference::Unlinked,
        }
    }
}

/// A cooked package's header read, a `.uasset` or the start of a container's package: its names, the classes it imports
/// and the objects it exports. What reads an object takes the bytes its objects lie in as `uexp`: the `.uexp`, or the whole
/// of a container's package.
pub struct Package<'a> {
    pub(crate) names: Vec<Cow<'a, str>>,
    pub(crate) imports: Vec<Import>,
    pub(crate) exports: Vec<Export>,
    pub(crate) header: u64,
    pub(crate) bulk_start: i64,
    pub(crate) unversioned: bool,
    pub(crate) engine: i32,
    // Whether nothing says that version but the shape of its header, which several share.
    pub(crate) guessed: bool,
    pub(crate) links: Option<Links<'a>>,
    pub(crate) resources: Vec<Resource>,
    pub(crate) departures: &'a Departures,
    pub(crate) mappings: Option<&'a Mappings>,
}

// A payload a container's package places in its header.
pub(crate) struct Resource {
    pub(crate) offset: u64,
    pub(crate) len: u64,
    pub(crate) flags: u32,
    pub(crate) file: u8,
}

pub(crate) struct Located<'b> {
    pub(crate) data: &'b [u8],
    pub(crate) at: u64,
    pub(crate) cooked: u64,
}

// The objects an import may lie in, one in another; outers that name each other end here.
const DEEPEST: usize = 64;
/// Every Unreal 5 is of this version or a later one, and every Unreal 4 of an earlier.
pub(crate) const FIVE: i32 = 1000;
// Where the engine's own numbers for places grew to eight bytes: Unreal 5's first release.
pub(crate) const LARGE_WORLDS: i32 = 1004;

impl<'a> Package<'a> {
    /// Reads its objects' properties by `mappings` where it keeps no property's name, as most games of Unreal 5 ship; without
    /// them those are refused with [`Refused::Unversioned`]. The engine they state is taken for its own where neither it nor
    /// its departures state one, and it could be.
    pub fn mapped(self, mappings: &'a Mappings) -> Package<'a> {
        let told = mappings.version().filter(|&version| self.guessed && bundle::shaped(version) == Some(self.engine));
        Package { mappings: Some(mappings), engine: told.unwrap_or(self.engine), guessed: self.guessed && told.is_none(), ..self }
    }

    /// Whether it keeps no property's name, so that reading what its objects hold takes [`Package::mapped`].
    pub fn unversioned(&self) -> bool {
        self.unversioned
    }

    /// The objects it exports.
    pub fn exports(&self) -> &[Export] {
        &self.exports
    }

    /// Its first export of the class named `class` that is not the class's default object.
    pub fn exported(&self, class: &str) -> Option<&Export> {
        self.exports.iter().find(|export| !export.is_default() && self.class(export).is_some_and(|named| one_name(named, class)))
    }

    /// The name of `export`'s class, where the package imports it.
    pub fn class(&self, export: &Export) -> Option<&str> {
        match export.class? {
            Import::Listed { name, .. } => Some(self.text(name)),
            Import::Apart(object) => self.links.as_ref()?.name(object),
        }
    }

    /// [`Package::class`] as the package stores it, where it does: a container's does not.
    pub fn class_name(&self, export: &Export) -> Option<Name> {
        match export.class? {
            Import::Listed { name, .. } => Some(name),
            Import::Apart(_) => None,
        }
    }

    /// How many entries its name map holds.
    pub fn name_count(&self) -> usize {
        self.names.len()
    }

    /// The texts of its name map, in its order.
    pub fn name_texts(&self) -> impl Iterator<Item = &str> {
        self.names.iter().map(|text| &**text)
    }

    /// The export `export` lies in, by the number its outer index gives.
    pub fn outer(&self, export: &Export) -> Option<usize> {
        export.outer.map(|n| n as usize)
    }

    /// The object `index` names, as a property or a map holds it: none for null, an index the package does not hold or
    /// an import lying in no package.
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

    /// The objects it imports, in the order it lists them, a package itself left out.
    pub fn imports(&self) -> impl Iterator<Item = Reference<'_>> + '_ {
        (0..self.imports.len() as i32).filter_map(|n| self.reference(-n - 1))
    }

    /// The packages it imports from, by the path the engine names each, in the order it lists them; without those of
    /// [`Package::unlinked`] that a container's package names by a number alone, as Unreal 4's to 5.2's do.
    pub fn packages(&self) -> impl Iterator<Item = Cow<'_, str>> + '_ {
        let listed = self.imports.iter().filter_map(|import| match *import {
            Import::Listed { outer: 0, name, .. } => Some(self.spelled(name)),
            Import::Listed { .. } => None,
            Import::Apart(object) => self.links.as_ref()?.script_package(object).map(Cow::Borrowed),
        });
        listed.chain(self.links.iter().flat_map(|links| links.paths()).map(Cow::Borrowed))
    }

    /// The packages a container's package imports from that were not given to [`Package::link`]: none for a `.uasset`,
    /// which states what it imports itself.
    pub fn unlinked(&self) -> Vec<PackageId> {
        self.links.as_ref().map_or_else(Vec::new, Links::unlinked)
    }

    /// Names what this package imports from the package numbered `id`, which `held` is.
    pub fn link(&mut self, id: PackageId, held: &Package) {
        let Some(mut links) = self.links.take() else { return };
        links.link(id, held, self.objects());
        self.links = Some(links);
    }

    // What a container's package names by hash: each import, and each export's class.
    pub(crate) fn objects(&self) -> impl Iterator<Item = u64> + '_ {
        let imports = self.imports.iter().chain(self.exports.iter().filter_map(|export| export.class.as_ref()));
        imports.filter_map(|import| if let Import::Apart(object) = import { Some(*object) } else { None })
    }

    /// The path the engine names it by, which a container's package states.
    pub fn path(&self) -> Option<&str> {
        self.links.as_ref().map(|links| &links.path[..])
    }

    /// The packages holding every object of the class named `class` it imports, where it knows the class of what it imports:
    /// of a container's, once it is linked.
    pub fn imported_of(&self, class: &str) -> Vec<Cow<'_, str>> {
        let imported = |reference| match reference {
            Reference::Imported { class: Some(held), package, .. } if one_name(&held, class) => Some(package),
            _ => None,
        };
        self.imports().filter_map(imported).collect()
    }

    /// `name`'s text without its number.
    pub fn text(&self, name: Name) -> &str {
        self.names.get(name.index as usize).map_or("", |text| text)
    }

    /// `name` spelled as the engine spells it: its text, and its number less one after an underscore where not zero.
    pub fn spelled(&self, name: Name) -> Cow<'_, str> {
        spell(self.text(name), name.number)
    }

    /// Whether `name` is `text` with no number, as the engine compares names: ignoring case.
    pub fn is(&self, name: Name, text: &str) -> bool {
        name.number == 0 && one_name(self.text(name), text)
    }

    /// `export`'s serialized bytes, inside `uexp`.
    pub fn data<'b>(&self, export: &Export, uexp: &'b [u8]) -> Result<&'b [u8], Refused> {
        uexp.get(self.range(export)?).ok_or(Refused::Short)
    }

    pub(crate) fn located<'b>(&self, export: &Export, uexp: &'b [u8]) -> Result<Located<'b>, Refused> {
        Ok(Located { data: self.data(export, uexp)?, at: export.start, cooked: export.cooked })
    }

    pub(crate) fn holds(&self, text: &str) -> bool {
        self.names.iter().any(|name| name.eq_ignore_ascii_case(text))
    }

    pub(crate) fn range(&self, export: &Export) -> Result<std::ops::Range<usize>, Refused> {
        let end = export.start.checked_add(export.len).ok_or(Refused::Layout("an export's place"))?;
        Ok(usize::try_from(export.start).map_err(|_| Refused::Short)?..usize::try_from(end).map_err(|_| Refused::Short)?)
    }

    pub(crate) fn name(&self, c: &mut Cursor) -> Result<Name, Refused> {
        let name = Name { index: c.u32()?, number: c.u32()? };
        match (name.index as usize) < self.names.len() {
            true => Ok(name),
            false => Err(Refused::Layout("a name")),
        }
    }

    // Whether its header lists a payload by the number `n`.
    pub(crate) fn payload(&self, n: i32) -> bool {
        usize::try_from(n).is_ok_and(|n| n < self.resources.len())
    }

    // Where in its `.uexp` the cook's place `offset` is; a container's package keeps none by it.
    pub(crate) fn in_uexp(&self, offset: u64) -> Option<u64> {
        offset.checked_sub(self.header).filter(|_| self.links.is_none())
    }

    pub(crate) fn bulk_start(&self) -> i64 {
        self.bulk_start
    }

    pub(crate) fn departures(&self) -> &Departures {
        self.departures
    }

    // The engine's file version, where what an object writes after its properties is known: Unreal 4's and Unreal 5's from its
    // first release on.
    pub(crate) fn released(&self) -> Result<i32, Refused> {
        if self.engine < FIVE || self.engine >= LARGE_WORLDS { Ok(self.engine) } else { Err(Refused::Version(self.engine.unsigned_abs())) }
    }

    /// Reads a number of eight bytes from Unreal 5 on and of four before, to a float.
    pub(crate) fn real(&self, c: &mut Cursor) -> Result<f32, Refused> {
        if self.engine >= LARGE_WORLDS { Ok(f64::from_bits(c.u64()?) as f32) } else { c.f32() }
    }

    // What a material writes after its properties is known of Unreal 4 alone.
    pub(crate) fn four(&self) -> Result<(), Refused> {
        if self.engine < FIVE { Ok(()) } else { Err(Refused::Version(self.engine.unsigned_abs())) }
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
