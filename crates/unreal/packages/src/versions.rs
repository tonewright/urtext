// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::ops::RangeInclusive;

use crate::Departures;
use urtext_cursor::Refused;

/// Which of Unreal 5's releases, by its minor number, and none for Unreal 4.26 and 4.27, which write alike.
pub(crate) type Release = Option<u8>;

// The file version each release states: two pairs share one. The engine passed through those between, and shipped none.
const RELEASES: [(Release, i32); 10] = [(None, 522), (Some(0), 1004), (Some(1), 1008), (Some(2), 1009), (Some(3), 1009), (Some(4), 1012), (Some(5), 1013), (Some(6), 1017), (Some(7), 1018), (Some(8), 1018)];
const FOURS: RangeInclusive<i32> = 511..=522;
const FIVES: RangeInclusive<i32> = Versions::FIVE..=1018;
// Every version of Unreal 5, shipped or not, is this one or later.
const FIRST_FIVE: i32 = 1000;

/// The engine's file versions a package may be of: one where something says it, or from the oldest to the newest its header
/// could be of where nothing does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Versions {
    oldest: i32,
    newest: i32,
}

impl Versions {
    /// Unreal 5's first release.
    pub(crate) const FIVE: i32 = 1004;
    /// Unreal 4's last.
    pub(crate) const LAST_FOUR: Versions = Versions::one(522);

    const fn one(version: i32) -> Versions {
        Versions { oldest: version, newest: version }
    }

    /// The one something states, refused where no reader here knows it: of Unreal 5 where `five`, of Unreal 4 otherwise.
    pub(crate) fn told(version: i32, five: bool) -> Result<Versions, Refused> {
        match if five { FIVES } else { FOURS }.contains(&version) {
            true => Ok(Versions::one(version)),
            false => Err(Refused::Version(version.unsigned_abs())),
        }
    }

    /// From Unreal 5's release `first` to its release `last`, by their minor numbers.
    pub(crate) fn from_to(first: u8, last: u8) -> Versions {
        let of = |minor| RELEASES.iter().find(|release| release.0 == Some(minor)).map_or(0, |release| release.1);
        Versions { oldest: of(first), newest: of(last) }
    }

    /// Each version Unreal 5 was released at, the oldest first.
    pub(crate) fn fives() -> impl Iterator<Item = Versions> {
        let mut last = 0;
        RELEASES.into_iter().map(|release| release.1).filter(move |&version| version >= Versions::FIVE && std::mem::replace(&mut last, version) != version).map(Versions::one)
    }

    /// Those of both; its own where they share none.
    pub(crate) fn narrowed(self, to: RangeInclusive<i32>) -> Versions {
        let (oldest, newest) = (self.oldest.max(*to.start()), self.newest.min(*to.end()));
        if oldest <= newest { Versions { oldest, newest } } else { self }
    }

    /// From its oldest to the newest of `later`.
    pub(crate) fn to(self, later: Versions) -> Versions {
        Versions { newest: later.newest, ..self }
    }

    /// The oldest it may be, by which a header is laid out: each it may be writes that alike.
    pub(crate) fn oldest(self) -> i32 {
        self.oldest
    }

    /// Whether it is of Unreal 5.
    pub(crate) fn five(self) -> bool {
        self.oldest >= Versions::FIVE
    }

    /// Whether it is `version` or a later one; refused where it may be either.
    pub(crate) fn since(self, version: i32) -> Result<bool, Refused> {
        match (self.oldest >= version, self.newest >= version) {
            (true, _) => Ok(true),
            (_, false) => Ok(false),
            _ => Err(Refused::Unsure),
        }
    }

    /// How many of `marks`, in their order, it has come to: as few as its oldest has and as many as its newest.
    pub(crate) fn passed(self, marks: &[i32]) -> RangeInclusive<usize> {
        marks.partition_point(|&mark| mark <= self.oldest)..=marks.partition_point(|&mark| mark <= self.newest)
    }

    /// The releases that may have cooked it: several where they share a version, and none where no release is of it.
    pub(crate) fn releases(self) -> impl Iterator<Item = Release> {
        RELEASES.into_iter().filter(move |release| (self.oldest..=self.newest).contains(&release.1)).map(|release| release.0)
    }
}

impl Departures {
    /// The version it gives a package that states none, where it is one of Unreal 5 as the package is, or of Unreal 4.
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
