// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

mod level;
mod rendering;

use crate::mesh::{self, Lod, Slot};
use crate::package::Located;
use crate::{property, Export, Package};
use urtext_cursor::{Cursor, Refused};

// The engine keeps no more levels of a static mesh, and as many screen sizes whatever it keeps.
const MOST_LEVELS: usize = 8;
const WINDED: Refused = Refused::Layout("a mesh the wind moves");

// Which of Unreal 5's releases wrote it, and none for Unreal 4.26 and 4.27, which write alike.
type Release = Option<u8>;

/// A cooked `UStaticMesh`: its material slots and its levels of detail.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct StaticMesh {
    /// Its material slots, as its sections name them by place.
    pub slots: Vec<Slot>,
    /// Its levels of detail, most detailed first. Their sections name no bones.
    pub lods: Vec<Lod>,
    /// Whether Nanite draws it. Its full detail is then in Nanite's clusters, which are not read, and its levels are what the
    /// engine draws where Nanite does not run.
    pub nanite: bool,
}

impl StaticMesh {
    /// The static mesh `package` exports; none where it exports none. Refused where an engine before Unreal 4.26 wrote it,
    /// where the wind moves it as SpeedTree's trees, and where its object holds more than is known.
    pub fn read(package: &Package, uexp: &[u8]) -> Result<Option<StaticMesh>, Refused> {
        let Some(export) = package.exported("StaticMesh") else { return Ok(None) };
        let releases = releases(package.engine, package.guessed).ok_or(Refused::Version(package.engine.unsigned_abs()))?;
        let Located { data, at, .. } = package.located(export, uexp)?;
        settled(releases.iter().map(|&release| Reader { package, at, release }.mesh(data, export))).map(Some)
    }
}

// What the readings of one mesh by each release that may have written it come to. What tells two releases apart moves all
// that follows it, so the mesh ends where its object does in its own reading, and in another only where it holds none of that
// and both are alike.
pub(crate) fn settled(readings: impl Iterator<Item = Result<StaticMesh, Refused>>) -> Result<StaticMesh, Refused> {
    let unclear = Refused::Layout("a static mesh");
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
        // A reading by another release ends anywhere, and only its own comes as far as the wind.
        None if refused.contains(&WINDED) => Err(WINDED),
        None if alike(&refused) => Err(refused.pop().unwrap_or(unclear)),
        None => Err(unclear),
    }
}

// The releases that may have written a package of the engine's file version `engine`: several where they share it, or where it
// is `guessed`; none where no release is of it, as those the engine passed through between two are not.
fn releases(engine: i32, guessed: bool) -> Option<&'static [Release]> {
    Some(match engine {
        522 => &[None],
        1004 if guessed => &[Some(0), Some(1)],
        1004 => &[Some(0)],
        1008 => &[Some(1)],
        1009 => &[Some(2), Some(3)],
        1012 if guessed => &[Some(4), Some(5)],
        1012 => &[Some(4)],
        1013 => &[Some(5)],
        1017 if guessed => &[Some(6), Some(7), Some(8)],
        1017 => &[Some(6)],
        1018 => &[Some(7), Some(8)],
        _ => return None,
    })
}

struct Reader<'p> {
    package: &'p Package<'p>,
    // Where its object begins in what holds it.
    at: u64,
    release: Release,
}

impl Reader<'_> {
    // Whether Unreal 5's `minor` release or a later one wrote it.
    fn since(&self, minor: u8) -> bool {
        self.release >= Some(minor)
    }

    fn mesh(&self, data: &[u8], export: &Export) -> Result<StaticMesh, Refused> {
        let (package, departures) = (self.package, self.package.departures());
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
        c.skip(2)?;
        if !c.bool()? {
            return Err(Refused::Layout("a mesh not cooked"));
        }
        c.skip(if body_apart { 0 } else { 4 } + 4 + 16)?;
        c.list(4)?;
        let count = c.count()?;
        if count > MOST_LEVELS {
            return Err(Refused::Layout("a mesh's level count"));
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
            return Err(Refused::Layout("a static mesh's end"));
        }
        Ok(StaticMesh { slots, lods, nanite })
    }

    fn bounds(&self, c: &mut Cursor) -> Result<(), Refused> {
        (0..3 + 3 + 1).try_for_each(|_| self.package.real(c).map(drop))
    }
}
