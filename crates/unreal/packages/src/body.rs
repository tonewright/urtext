// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::borrow::Cow;
use std::fmt;
use std::ops::{Deref, DerefMut};

use crate::bulk::{bulk, Place};
use crate::departures::Departures;
use crate::object::Object;
use crate::reference::Reference;
use crate::stated::Of;
use crate::tag::{stated, Tag};
use crate::value::{Property, Walk};
use crate::versions::Versions;
use urtext_cursor::{Cursor, Refused};
use urtext_fields::Fields;

const GUID: usize = 16;

/// The bytes of an object, read from its first on. It is a [`Cursor`] that also knows the object's package, so that a reader of
/// a class asks it for what is written in the package's terms, such as names. Hosts use the readers instead.
#[derive(Clone)]
pub struct Body<'p> {
    object: Object<'p>,
    c: Cursor<'p>,
}

impl fmt::Debug for Body<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Body").field("object", &self.object).field("at", &self.c.at()).finish_non_exhaustive()
    }
}

impl<'p> Deref for Body<'p> {
    type Target = Cursor<'p>;

    fn deref(&self) -> &Cursor<'p> {
        &self.c
    }
}

impl DerefMut for Body<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.c
    }
}

impl<'p> Body<'p> {
    /// Begins to read `object`. Fails with [`Refused::Short`] if its bytes lie outside the package's.
    pub fn of(object: Object<'p>) -> Result<Body<'p>, Refused> {
        Ok(Body { object, c: Cursor::new(object.data()?) })
    }

    /// Returns the object.
    pub fn object(&self) -> Object<'p> {
        self.object
    }

    /// The versions that its package may have.
    pub fn versions(&self) -> Versions {
        self.object.header().versions
    }

    /// How its package departs from what the stock engine writes.
    pub fn departures(&self) -> &'p Departures {
        self.object.header().departures
    }

    /// Returns what the readers keep with the package, such as an answer that takes all its objects to find. It is made by the
    /// first call.
    ///
    /// # Panics
    ///
    /// Panics if an earlier call asked for another type.
    pub fn kept<T: Default + Send + Sync + 'static>(&self) -> &'p T {
        self.object.package().kept()
    }

    /// The offset in the package's bytes of what comes next.
    pub fn place(&self) -> u64 {
        self.object.export().start + self.c.at() as u64
    }

    /// The offset that the cook wrote the object at, from which offsets inside it may count.
    pub fn cooked(&self) -> u64 {
        self.object.export().cooked
    }

    /// Calls `seen` with each property that the object states, and passes over the GUID that may follow them, to what its class
    /// writes itself.
    pub fn properties(&mut self, seen: impl FnMut(Tag<'_, 'p>) -> Result<(), Refused>) -> Result<(), Refused> {
        stated(&mut self.c, self.object.header(), Of::object(self.object), seen)?;
        if !self.object.export().is_default() && self.c.bool()? {
            self.c.skip(GUID)?;
        }
        Ok(())
    }

    /// Reads the properties of the engine's struct `named`, which has no tag.
    pub fn structure(&mut self, named: &'p str) -> Result<Vec<Property<'p>>, Refused> {
        let package = self.object.header();
        let schema = package.mappings.and_then(|mappings| mappings.schema(named));
        Walk::new(package, self.c.left()).fields(&mut self.c, Of::structure(schema, named), 0)
    }

    /// Reads a name.
    pub fn name(&mut self) -> Result<Cow<'p, str>, Refused> {
        let package = self.object.header();
        package.name(&mut self.c).map(|name| package.spelled(name))
    }

    /// Reads a reference to an object, `None` if it refers to none.
    pub fn reference(&mut self) -> Result<Option<Reference<'p>>, Refused> {
        self.c.i32().map(|index| self.object.header().reference(index))
    }

    /// Reads a real, which Unreal 5 writes in eight bytes and Unreal 4 in four.
    pub fn real(&mut self) -> Result<f32, Refused> {
        if self.versions().five() { Ok(f64::from_bits(self.c.u64()?) as f32) } else { self.c.f32() }
    }

    /// Passes over `count` [reals](Body::real).
    pub fn pass_reals(&mut self, count: usize) -> Result<(), Refused> {
        self.versions().pass_reals(&mut self.c, count)
    }

    /// Whether the number of a payload that the package's header lists comes next.
    pub fn numbers_a_payload(&self) -> bool {
        let listed = self.object.header().resources.len();
        self.c.clone().i32().is_ok_and(|n| usize::try_from(n).is_ok_and(|n| n < listed))
    }

    /// Reads where a payload lies, and passes over its bytes if they come next.
    pub fn bulk(&mut self) -> Result<Place, Refused> {
        bulk(&mut self.c, self.object.header(), self.object.export().start)
    }
}
