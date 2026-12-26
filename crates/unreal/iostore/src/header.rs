// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt;
use urtext_cursor::{Cursor, Refused};
use urtext_ids::PackageId;

const MAGIC: u32 = 0x496f_436e;
const VERSIONS: std::ops::RangeInclusive<u32> = 1..=6;
// The versions from which a header no longer counts its packages first, and no longer how many objects each exports.
const UNCOUNTED: u32 = 2;
const SLIM: u32 = 3;

/// The chunk an Unreal 5 container keeps under its own number ([`ChunkKind::Header`](crate::ChunkKind::Header)): the packages it holds
/// and, of each, those it imports from, which packages of Unreal 5.0 to 5.2 do not say themselves.
pub struct Header {
    packages: Vec<(PackageId, u32)>,
    entries: Vec<u8>,
    version: u32,
}

impl fmt::Debug for Header {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Header").finish_non_exhaustive()
    }
}

impl Header {
    /// Reads the chunk; [`Refused::Magic`] for Unreal 4's, whose packages say what they import from.
    pub fn read(chunk: &[u8]) -> Result<Header, Refused> {
        let mut c = Cursor::new(chunk);
        if c.u32()? != MAGIC {
            return Err(Refused::Magic);
        }
        let version = c.u32()?;
        if !VERSIONS.contains(&version) {
            return Err(Refused::Version(version));
        }
        c.skip(8 + if version < UNCOUNTED { 4 } else { 0 })?;
        let count = c.count()?;
        let ids = c.take(count.checked_mul(8).ok_or(Refused::Short)?)?;
        let mut packages: Vec<(PackageId, u32)> = ids.as_chunks().0.iter().zip(0..).map(|(id, n)| (PackageId(u64::from_le_bytes(*id)), n)).collect();
        packages.sort_unstable();
        let size = c.count()?;
        let entries = c.take(size)?.to_vec();
        let header = Header { packages, entries, version };
        match count * header.entry() <= size {
            true => Ok(header),
            false => Err(Refused::Layout("a package's entry")),
        }
    }

    /// The packages the container holds, by number.
    pub fn packages(&self) -> impl Iterator<Item = PackageId> + '_ {
        self.packages.iter().map(|(id, _)| *id)
    }

    /// The packages `package` imports from, in the order it counts them; none where the container does not hold it.
    pub fn imported(&self, package: PackageId) -> Result<Option<Vec<PackageId>>, Refused> {
        let Ok(at) = self.packages.binary_search_by_key(&package, |(id, _)| *id) else { return Ok(None) };
        // How many there are, and how far past that they lie.
        let at = self.packages[at].1 as usize * self.entry() + self.entry() - 16;
        let mut c = Cursor::new(&self.entries);
        c.seek(at)?;
        let (count, past) = (c.u32()? as usize, c.u32()? as usize);
        if count == 0 {
            return Ok(Some(Vec::new()));
        }
        c.seek(at + past)?;
        let ids = c.take(count.checked_mul(8).ok_or(Refused::Short)?)?;
        Ok(Some(ids.as_chunks().0.iter().map(|id| PackageId(u64::from_le_bytes(*id))).collect()))
    }

    fn entry(&self) -> usize {
        if self.version < SLIM { 24 } else { 16 }
    }
}
