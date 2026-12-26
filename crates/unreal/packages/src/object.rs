// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt;
use std::borrow::Cow;
use std::sync::OnceLock;

use crate::{Export, Header};
use urtext_cursor::Refused;

/// A cooked package whole: its header, and the bytes its objects lie in.
pub struct Package<'a> {
    header: Header<'a>,
    bytes: &'a [u8],
    // Each object that lies in another, after the number of that one, once asked for.
    within: OnceLock<Vec<(usize, usize)>>,
    // Whether it holds a provider of a texture's levels that lies in no texture, once one is missed.
    pub(crate) strays: OnceLock<bool>,
}

impl fmt::Debug for Package<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Package").field("header", &self.header).field("len", &self.bytes.len()).finish_non_exhaustive()
    }
}

/// One object of a package, which every reader of an asset takes: what the header says of it, and its bytes.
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
    /// The package `header` begins, its objects in `bytes`: the `.uexp`, or the whole of a container's package.
    pub fn new(header: Header<'a>, bytes: &'a [u8]) -> Package<'a> {
        Package { header, bytes, within: OnceLock::new(), strays: OnceLock::new() }
    }

    /// Its header.
    pub fn header(&self) -> &Header<'a> {
        &self.header
    }

    /// The bytes its objects lie in.
    pub fn bytes(&self) -> &'a [u8] {
        self.bytes
    }

    /// Its objects, in the order its header lists them.
    pub fn objects(&self) -> impl ExactSizeIterator<Item = Object<'_>> {
        (0..self.header.exports().len()).map(|number| Object { package: self, number })
    }

    /// Its object of this number, as [`Reference::Exported`](crate::Reference::Exported) gives it.
    pub fn object(&self, number: usize) -> Option<Object<'_>> {
        (number < self.header.exports().len()).then_some(Object { package: self, number })
    }

    /// What `read` makes of the first object it takes, none where it takes none: `package.find(Texture::read)` is the
    /// package's texture.
    pub fn find<'p, T>(&'p self, mut read: impl FnMut(Object<'p>) -> Result<Option<T>, Refused>) -> Result<Option<T>, Refused> {
        self.objects().find_map(|object| read(object).transpose()).transpose()
    }
}

impl<'p> Object<'p> {
    /// Its number in its package.
    pub fn number(self) -> usize {
        self.number
    }

    /// Its package.
    pub fn package(self) -> &'p Package<'p> {
        self.package
    }

    /// Its package's header.
    pub fn header(self) -> &'p Header<'p> {
        &self.package.header
    }

    /// What its package's header lists of it.
    pub fn export(self) -> &'p Export {
        &self.header().exports()[self.number]
    }

    /// Its name, as the engine spells it.
    pub fn name(self) -> Cow<'p, str> {
        self.header().spelled(self.export().name)
    }

    /// Its class's name; none where [`Header::class`] gives none.
    pub fn class(self) -> Option<&'p str> {
        self.header().class(self.export())
    }

    /// Whether it is of one of `classes`, and not its class's default object, which holds nothing of its own.
    pub fn is_a(self, classes: &[&str]) -> bool {
        self.header().is_a(self.export(), classes)
    }

    /// The object it lies in; none where that is the package itself.
    pub fn outer(self) -> Option<Object<'p>> {
        self.package.object(self.header().outer(self.export())?)
    }

    /// The objects that lie in it, in the order the header lists them: a skeletal mesh's morph targets.
    pub fn inner(self) -> impl Iterator<Item = Object<'p>> {
        let Object { package, number } = self;
        let within = package.within.get_or_init(|| {
            let mut within: Vec<_> = package.header.exports().iter().enumerate().filter_map(|(n, export)| Some((package.header.outer(export)?, n))).collect();
            within.sort_unstable();
            within
        });
        within[within.partition_point(|&(outer, _)| outer < number)..].iter().take_while(move |&&(outer, _)| outer == number).map(move |&(_, number)| Object { package, number })
    }

    /// Its bytes.
    pub fn data(self) -> Result<&'p [u8], Refused> {
        self.header().data(self.export(), self.package.bytes)
    }
}
