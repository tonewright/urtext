// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

mod level;
mod rendering;

use crate::mesh::{self, Lod, Slot};
use crate::object::Located;
use crate::versions::Release;
use crate::{property, Export, Header, Object};
use urtext_cursor::{Cursor, Refused};
use urtext_fields::Fields;

// The most levels the engine keeps of a static mesh. It writes as many screen sizes, however many levels there are.
const MOST_LEVELS: usize = 8;
const WINDED: Refused = Refused::unsupported("a SpeedTree mesh");

/// A cooked `UStaticMesh`: its material slots and its levels of detail.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct StaticMesh {
    /// The material slots, which [`Section::slot`](crate::Section::slot) indexes.
    pub slots: Vec<Slot>,
    /// The levels of detail, most detailed first. Their sections have no bones.
    pub lods: Vec<Lod>,
    /// Whether Nanite draws the mesh. The full detail is then in Nanite's clusters, which are not read, and `lods` is
    /// what the engine draws where Nanite does not run.
    pub nanite: bool,
}

impl StaticMesh {
    /// The classes that [`StaticMesh::read`] reads.
    pub const CLASSES: &[&str] = &["StaticMesh"];

    /// Reads `object` as a static mesh. Returns `None` if it is of another class. Fails with [`Refused::Version`] if
    /// its engine version is not that of a release from 4.26 to 5.8. Fails with [`Refused::Unsupported`] if the wind
    /// moves it (SpeedTree), and with [`Refused::Malformed`] if the object holds more than this reader knows.
    pub fn read(object: Object) -> Result<Option<StaticMesh>, Refused> {
        if !object.is_a(StaticMesh::CLASSES) {
            return Ok(None);
        }
        let (package, export) = (object.header(), object.export());
        let mut releases = package.versions.releases().peekable();
        releases.peek().ok_or(Refused::Version(package.versions.oldest().unsigned_abs()))?;
        let Located { data, at, .. } = object.located()?;
        settled(releases.map(|release| Reader { package, at, release }.mesh(data, export))).map(Some)
    }
}

// Picks among the readings of one mesh, one for each release that may have written it. Whatever two releases write
// differently shifts all that follows, so the right reading ends where the object does. Another ends there only if the
// mesh has nothing that differs, and both then read alike.
pub(crate) fn settled(readings: impl Iterator<Item = Result<StaticMesh, Refused>>) -> Result<StaticMesh, Refused> {
    let unclear = Refused::Malformed("a static mesh");
    let (mut read, mut refused) = (Vec::new(), Vec::new());
    for reading in readings {
        match reading {
            Ok(mesh) => read.push(mesh),
            Err(why) => refused.push(why),
        }
    }
    let alike = |whys: &[Refused]| whys.iter().all(|why| *why == whys[0]);
    match read.pop() {
        Some(mesh) if read.iter().all(|other| *other == mesh) => Ok(mesh),
        Some(_) => Err(unclear),
        // The reading of a wrong release may fail anywhere, but only the right one gets as far as the wind.
        None if refused.contains(&WINDED) => Err(WINDED),
        None if alike(&refused) => Err(refused.pop().unwrap_or(unclear)),
        None => Err(unclear),
    }
}

struct Reader<'p> {
    package: &'p Header<'p>,
    // Where the object begins in the package's bytes.
    at: u64,
    release: Release,
}

impl Reader<'_> {
    fn since(&self, minor: u8) -> bool {
        self.release >= Some(minor)
    }

    fn mesh(&self, data: &[u8], export: &Export) -> Result<StaticMesh, Refused> {
        let (package, departures) = (self.package, self.package.departures);
        let mut c = Cursor::new(data);
        let (mut body_apart, mut distanced) = (false, false);
        property::tagged(&mut c, package, export, |tag| {
            for (named, held) in [(&departures.bodies_apart, &mut body_apart), (&departures.level_distances, &mut distanced)] {
                if named.as_deref().is_some_and(|named| tag.is(package, named)) {
                    *held = tag.boolean()?;
                }
            }
            Ok(())
        })?;
        c.skip(crate::stripped::SIZE)?;
        if !c.bool()? {
            return Err(Refused::unsupported("an uncooked mesh"));
        }
        c.skip(if body_apart { 0 } else { 4 } + 4 + 16)?;
        c.list(4)?;
        let count = c.count()?;
        if count > MOST_LEVELS {
            return Err(Refused::Malformed("a mesh's level count"));
        }
        let lods = (0..count).map(|_| self.level(&mut c)).collect::<Result<Vec<Lod>, Refused>>()?;
        c.skip(1)?;
        let nanite = self.rendering(&mut c, count)?;
        if distanced && c.bool()? {
            c.skip(8 * 8)?;
        }
        if self.release.is_none() && c.bool()? {
            c.list(12)?;
            c.list(2)?;
        }
        if c.bool()? {
            return Err(WINDED);
        }
        let slots = mesh::slots(&mut c, package, false, self.since(6))?;
        if c.left() != 0 {
            return Err(Refused::Malformed("a static mesh's end"));
        }
        Ok(StaticMesh { slots, lods, nanite })
    }

    fn bounds(&self, c: &mut Cursor) -> Result<(), Refused> {
        self.package.versions.pass_reals(c, 3 + 3 + 1)
    }
}
