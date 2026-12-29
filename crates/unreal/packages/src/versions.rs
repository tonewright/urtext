// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::ops::RangeInclusive;

use crate::Departures;
use urtext_cursor::{Cursor, Refused};

/// A release of the engine: the minor number of one of Unreal 5, or `None` for Unreal 4.26 and 4.27, which write alike.
pub type Release = Option<u8>;

// The file version that each release states. Two pairs share one. The versions between them were never released.
const RELEASES: [(Release, i32); 10] = [(None, FOUR), (Some(0), 1004), (Some(1), 1008), (Some(2), 1009), (Some(3), 1009), (Some(4), 1012), (Some(5), 1013), (Some(6), 1017), (Some(7), NEWEST), (Some(8), NEWEST)];
// The last of Unreal 4, and the newest.
const FOUR: i32 = 522;
const NEWEST: i32 = 1018;
// From 511 on, an export states its size and its place in eight bytes.
const FOURS: RangeInclusive<i32> = 511..=FOUR;
const FIVES: RangeInclusive<i32> = Versions::FIVE..=NEWEST;
// Every version of Unreal 5, released or not, is this one or later.
const FIRST_FIVE: i32 = 1000;

/// The file versions that a package may have: a single one if something states it, or else all that its header could be
/// of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Versions {
    oldest: i32,
    newest: i32,
}

impl Versions {
    /// The file version of Unreal 5.0.
    pub const FIVE: i32 = Versions::of(0);
    // Unreal 4.26 and 4.27.
    pub(crate) const LAST_FOUR: Versions = Versions::one(FOUR);

    /// Returns the file version that Unreal 5.`minor` states, or that of the newest release if it is later. 5.2 and 5.3 share
    /// one, and so do 5.7 and 5.8.
    pub const fn of(minor: u8) -> i32 {
        let mut n = 1 + minor as usize;
        if n >= RELEASES.len() {
            n = RELEASES.len() - 1;
        }
        RELEASES[n].1
    }

    const fn one(version: i32) -> Versions {
        Versions { oldest: version, newest: version }
    }

    pub(crate) fn told(version: i32, five: bool) -> Result<Versions, Refused> {
        match if five { FIVES } else { FOURS }.contains(&version) {
            true => Ok(Versions::one(version)),
            false => Err(Refused::Version(version.unsigned_abs())),
        }
    }

    pub(crate) fn from_to(first: u8, last: u8) -> Versions {
        Versions { oldest: Versions::of(first), newest: Versions::of(last) }
    }

    pub(crate) fn fives() -> impl Iterator<Item = Versions> {
        let mut last = 0;
        RELEASES.into_iter().map(|release| release.1).filter(move |&version| version != FOUR && std::mem::replace(&mut last, version) != version).map(Versions::one)
    }

    // Unchanged if the two ranges share no version.
    pub(crate) fn narrowed(self, to: RangeInclusive<i32>) -> Versions {
        let (oldest, newest) = (self.oldest.max(*to.start()), self.newest.min(*to.end()));
        if oldest <= newest { Versions { oldest, newest } } else { self }
    }

    pub(crate) fn to(self, later: Versions) -> Versions {
        Versions { newest: later.newest, ..self }
    }

    // Headers are laid out by this one: all versions in the range write them alike.
    pub(crate) fn oldest(self) -> i32 {
        self.oldest
    }

    /// Whether they are of Unreal 5.
    pub fn five(self) -> bool {
        self.oldest >= Versions::FIVE
    }

    pub(crate) fn pass_reals(self, c: &mut Cursor, count: usize) -> Result<(), Refused> {
        c.skip(if self.five() { 8 } else { 4 } * count)
    }

    /// Whether they are `version` or later. Fails with [`Refused::Unsure`] if only some are.
    pub fn since(self, version: i32) -> Result<bool, Refused> {
        match (self.oldest >= version, self.newest >= version) {
            (true, _) => Ok(true),
            (_, false) => Ok(false),
            _ => Err(Refused::Unsure),
        }
    }

    /// Returns how many of `marks`, which rise, the package has reached: from what its oldest version has to what its newest has.
    pub fn passed(self, marks: &[i32]) -> RangeInclusive<usize> {
        marks.partition_point(|&mark| mark <= self.oldest)..=marks.partition_point(|&mark| mark <= self.newest)
    }

    /// Returns the releases from Unreal 4.26 on that have one of them, or none if no release does.
    pub fn releases(self) -> impl Iterator<Item = Release> {
        RELEASES.into_iter().filter(move |release| (self.oldest..=self.newest).contains(&release.1)).map(|release| release.0)
    }

    /// Fails with [`Refused::Version`] unless one of the [releases](Versions::releases) has one of them.
    pub fn need_release(self) -> Result<(), Refused> {
        if self.releases().next().is_some() { Ok(()) } else { Err(self.refused()) }
    }

    /// Fails with [`Refused::Version`] unless they are of Unreal 4.
    pub fn need_four(self) -> Result<(), Refused> {
        if self.five() { Err(self.refused()) } else { Ok(()) }
    }

    /// Fails with [`Refused::Version`] unless the package is of Unreal 4.26 or 4.27.
    pub fn need_last_four(self) -> Result<(), Refused> {
        if self == Versions::LAST_FOUR { Ok(()) } else { Err(self.refused()) }
    }

    fn refused(self) -> Refused {
        Refused::Version(self.oldest.unsigned_abs())
    }
}

impl Departures {
    // Returns `None` if the version is of Unreal 4 and the package of Unreal 5, or the reverse.
    pub(crate) fn given(&self, five: bool) -> Result<Option<Versions>, Refused> {
        self.unstated.filter(|&version| (version >= FIRST_FIVE) == five).map(|version| Versions::told(version, five)).transpose()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_span_of_versions_is_unsure_only_of_what_comes_between_its_ends() {
        let span = Versions::from_to(2, 5);
        assert_eq!([1008, 1009, 1010, 1013, 1014].map(|version| span.since(version)), [Ok(true), Ok(true), Err(Refused::Unsure), Err(Refused::Unsure), Ok(false)]);
        assert_eq!((span.passed(&[1004, 1012, 1018]), span.releases().collect::<Vec<_>>()), (1..=2, [2, 3, 4, 5].map(Some).to_vec()));
        assert_eq!([span.narrowed(1012..=1012), span.narrowed(1013..=2000), span.narrowed(1014..=1014)], [Versions::from_to(4, 4), Versions::from_to(5, 5), span]);
        assert_eq!(Versions::fives().map(Versions::oldest).collect::<Vec<_>>(), [1004, 1008, 1009, 1012, 1013, 1017, 1018]);
    }
}
