// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt;
use std::borrow::Cow;
use std::sync::OnceLock;

use crate::{Export, Header};
use urtext_cursor::Refused;

/// A cooked package: its header, and the bytes its objects lie in.
pub struct Package<'a> {
    header: Header<'a>,
    bytes: &'a [u8],
    // Each object that lies in another, after the index of that one. Sorted.
    within: OnceLock<Vec<(usize, usize)>>,
    // Whether an Oodle storage provider lies outside every texture. Only looked up when a texture has none of its own.
    pub(crate) strays: OnceLock<bool>,
}

impl fmt::Debug for Package<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Package").field("header", &self.header).field("len", &self.bytes.len()).finish_non_exhaustive()
    }
}

/// One object of a package: its entry in the header and its bytes. Every asset reader takes one.
#[derive(Clone, Copy)]
pub struct Object<'p> {
    package: &'p Package<'p>,
    number: usize,
}

impl fmt::Debug for Object<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Object").field("name", &self.name()).field("class", &self.class()).field("number", &self.number).finish_non_exhaustive()
    }
}

impl<'a> Package<'a> {
    /// Joins `header` with `bytes`, which its objects lie in: the `.uexp`, or the whole of a container's package.
    pub fn new(header: Header<'a>, bytes: &'a [u8]) -> Package<'a> {
        Package { header, bytes, within: OnceLock::new(), strays: OnceLock::new() }
    }

    /// Returns the package's header.
    pub fn header(&self) -> &Header<'a> {
        &self.header
    }

    /// Returns the bytes that the package's objects lie in.
    pub fn bytes(&self) -> &'a [u8] {
        self.bytes
    }

    /// Returns the package's objects, in the order of [`Header::exports`].
    pub fn objects(&self) -> impl ExactSizeIterator<Item = Object<'_>> {
        (0..self.header.exports().len()).map(|number| Object { package: self, number })
    }

    /// Returns the object at `number` in [`Header::exports`], or `None` if there is none.
    pub fn object(&self, number: usize) -> Option<Object<'_>> {
        (number < self.header.exports().len()).then_some(Object { package: self, number })
    }

    /// Calls `read` on each object in turn and returns the first value it gives, or `None` if it gives none. Stops at
    /// the first error. `package.find(Texture::read)` returns the package's first texture.
    pub fn find<'p, T>(&'p self, mut read: impl FnMut(Object<'p>) -> Result<Option<T>, Refused>) -> Result<Option<T>, Refused> {
        self.objects().find_map(|object| read(object).transpose()).transpose()
    }
}

impl<'p> Object<'p> {
    /// Returns the object's index in [`Header::exports`].
    pub fn number(self) -> usize {
        self.number
    }

    /// Returns the package that holds the object.
    pub fn package(self) -> &'p Package<'p> {
        self.package
    }

    /// Returns the header of the object's package.
    pub fn header(self) -> &'p Header<'p> {
        &self.package.header
    }

    /// Returns the object's entry in the header.
    pub fn export(self) -> &'p Export {
        &self.header().exports()[self.number]
    }

    /// Returns the object's name, as the engine spells it.
    pub fn name(self) -> Cow<'p, str> {
        self.header().spelled(self.export().name)
    }

    /// Returns the name of the object's class, or `None` if [`Header::class`] does.
    pub fn class(self) -> Option<&'p str> {
        self.header().class(self.export())
    }

    /// Returns whether the object is of one of `classes`, ignoring case, and is not a class default object.
    pub fn is_a(self, classes: &[&str]) -> bool {
        self.header().is_a(self.export(), classes)
    }

    /// Returns the object that this one lies in, or `None` if it lies in the package itself.
    pub fn outer(self) -> Option<Object<'p>> {
        self.package.object(self.header().outer(self.export())?)
    }

    /// Returns the objects that lie directly in it, such as a skeletal mesh's morph targets, in the header's order.
    pub fn inner(self) -> impl Iterator<Item = Object<'p>> {
        let Object { package, number } = self;
        let within = package.within.get_or_init(|| {
            let mut within: Vec<_> = package.header.exports().iter().enumerate().filter_map(|(n, export)| Some((package.header.outer(export)?, n))).collect();
            within.sort_unstable();
            within
        });
        within[within.partition_point(|&(outer, _)| outer < number)..].iter().take_while(move |&&(outer, _)| outer == number).map(move |&(_, number)| Object { package, number })
    }

    /// Returns the object's serialized bytes. Fails with [`Refused::Short`] if they lie outside the package's bytes.
    pub fn data(self) -> Result<&'p [u8], Refused> {
        self.header().data(self.export(), self.package.bytes)
    }

    pub(crate) fn located(self) -> Result<Located<'p>, Refused> {
        Ok(Located { data: self.data()?, at: self.export().start, cooked: self.export().cooked })
    }
}

pub(crate) struct Located<'b> {
    pub(crate) data: &'b [u8],
    pub(crate) at: u64,
    pub(crate) cooked: u64,
}
