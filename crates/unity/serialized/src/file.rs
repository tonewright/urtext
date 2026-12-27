// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt;
use std::ops::Range;
use std::sync::Arc;

use urtext_cursor::{Cursor, Ranges, Refused};
use urtext_trees::{Hash128, Kind, Missed, Tree, Trees};

use crate::head::{Head, LARGE};

const SCRIPTED: i32 = 114;
// The first format whose types list the types they hold references to.
const DEPENDENT: u32 = 21;

/// An opened serialized file: its objects by number, without their bytes.
pub struct SerializedFile {
    format: u32,
    engine: String,
    kinds: Vec<Kind>,
    // The tree of each kind, unless it is stripped.
    own: Vec<Option<Arc<Tree>>>,
    // In order of their numbers.
    objects: Vec<Object>,
    externals: Names,
}

/// An object of a serialized file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Object {
    /// The object's number, by which references name it.
    pub id: i64,
    /// The offset of its first byte in the file.
    pub at: u64,
    /// The number of its bytes.
    pub size: u32,
    /// The index of its kind in [`SerializedFile::kinds`].
    pub kind: u32,
}

impl fmt::Debug for SerializedFile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SerializedFile").field("format", &self.format).field("engine", &self.engine).field("objects", &self.objects.len()).finish_non_exhaustive()
    }
}

impl SerializedFile {
    /// Reads what the file holds, but none of its objects. `source` is the file, a `&OnDisk` for one. The file's type
    /// trees are kept in `trees`, which the files of one game share. It reads formats 17 to 22, which Unity 5.5 to 6.4
    /// write.
    ///
    /// Fails with [`Refused::Version`] for another format, and with [`Refused::Magic`] for a file of another kind. A file
    /// that is refused leaves nothing in `trees`.
    pub fn read(source: &mut dyn Ranges, trees: &Trees) -> Result<SerializedFile, Refused> {
        let Head { format, data, len, metadata } = Head::read(source)?;
        let mut c = Cursor::new(&metadata);
        let engine = text(&mut c)?.trim().to_string();
        // The platform the file was made for.
        c.skip(4)?;
        let with_trees = c.u8()? != 0;
        let held = (0..c.count()?).map(|_| kind(&mut c, format, with_trees, trees)).collect::<Result<Vec<_>, _>>()?;
        let (kinds, own): (Vec<_>, Vec<_>) = held.into_iter().unzip();
        let objects = (0..c.count()?).map(|_| Object::read(&mut c, format, data)).collect::<Result<_, _>>()?;
        let objects = placed(objects, kinds.len(), data..len)?;
        // The scripts of the objects, each a reference.
        for _ in 0..c.count()? {
            c.skip(4)?;
            c.align(4)?;
            c.skip(8)?;
        }
        let mut externals = Names::default();
        for _ in 0..c.count()? {
            // An empty name, then the GUID and the type of an asset, which the path makes needless.
            c.until_null()?;
            c.skip(16 + 4)?;
            externals.push(text(&mut c)?);
        }
        // The rest is not read: the types of managed references, and a line of the author's.
        for (kind, tree) in kinds.iter().zip(&own) {
            tree.iter().for_each(|tree| trees.keep(*kind, tree));
        }
        Ok(SerializedFile { format, engine, kinds, own, objects, externals })
    }

    /// The version of the file's format.
    pub fn format(&self) -> u32 {
        self.format
    }

    /// The version of the engine that wrote the file (`2019.4.41f1`), if the game did not strip or change it.
    pub fn engine(&self) -> &str {
        &self.engine
    }

    /// The objects, in order of their numbers.
    pub fn objects(&self) -> &[Object] {
        &self.objects
    }

    /// Returns the object numbered `id`.
    pub fn find(&self, id: i64) -> Option<&Object> {
        self.objects.binary_search_by_key(&id, |object| object.id).ok().map(|n| &self.objects[n])
    }

    /// The kinds of its objects. Many objects share one, so look a type tree up once for each kind.
    pub fn kinds(&self) -> &[Kind] {
        &self.kinds
    }

    /// Returns the type tree of the kind at `index` in [`SerializedFile::kinds`]: the file's own, or the one in `trees` of
    /// that kind, which may be one [supplied](Trees::supply). Fails with [`Refused::NoLayoutOf`] if neither has it.
    pub fn tree(&self, index: u32, trees: &Trees) -> Result<Arc<Tree>, Refused> {
        let kind = self.kinds.get(index as usize).ok_or(Refused::Malformed("the kind of an object"))?;
        self.look_up(index, trees).0.ok_or_else(|| Refused::NoLayoutOf(format!("class {kind}")))
    }

    /// Returns what [`SerializedFile::tree`] does, or `None` where it fails, and a note if neither this file nor another held
    /// the type tree.
    #[doc(hidden)]
    pub fn look_up(&self, index: u32, trees: &Trees) -> (Option<Arc<Tree>>, Option<Missed>) {
        match self.own.get(index as usize) {
            Some(None) => trees.look_up(&self.kinds[index as usize]),
            own => (own.cloned().flatten(), None),
        }
    }

    /// The files that this file's objects refer to, as it names them (`archive:/CAB-…/CAB-…`, `library/unity default
    /// resources`).
    pub fn externals(&self) -> impl ExactSizeIterator<Item = &str> {
        (0..self.externals.ends.len()).map(|n| self.externals.get(n))
    }

    /// Returns the name of the file that a [reference](urtext_trees::Reference::file) numbers `file`, or `None` for 0,
    /// which is this file, and for a number that this file does not list.
    pub fn external(&self, file: i32) -> Option<&str> {
        let n = usize::try_from(file).ok()?.checked_sub(1)?;
        (n < self.externals.ends.len()).then(|| self.externals.get(n))
    }
}

// Names in one string, as a file can refer to thousands of others and few are ever asked for.
#[derive(Default)]
struct Names {
    text: String,
    ends: Vec<usize>,
}

impl Names {
    fn push(&mut self, name: &str) {
        self.text.push_str(name);
        self.ends.push(self.text.len());
    }

    fn get(&self, n: usize) -> &str {
        &self.text[n.checked_sub(1).map_or(0, |before| self.ends[before])..self.ends[n]]
    }
}

impl Object {
    fn read(c: &mut Cursor, format: u32, data: u64) -> Result<Object, Refused> {
        c.align(4)?;
        let id = c.i64()?;
        let at = if format >= LARGE { c.u64()? } else { c.u32()?.into() };
        Ok(Object { id, at: data.checked_add(at).ok_or(Refused::Short)?, size: c.u32()?, kind: c.u32()? })
    }
}

// Returns the objects in order of their numbers, if each has a kind and bytes in `data` of its own.
fn placed(mut objects: Vec<Object>, kinds: usize, data: Range<u64>) -> Result<Vec<Object>, Refused> {
    // Objects that overlap could cost their size many times over to read.
    objects.sort_unstable_by_key(|object| (object.at, object.size));
    let mut last = data.start;
    for object in &objects {
        let end = object.at.checked_add(object.size.into()).filter(|&end| end <= data.end).ok_or(Refused::Short)?;
        if object.kind as usize >= kinds {
            return Err(Refused::Malformed("the type of an object"));
        }
        if object.size > 0 && std::mem::replace(&mut last, end) > object.at {
            return Err(Refused::Malformed("the place of an object that overlaps another"));
        }
    }
    objects.sort_unstable_by_key(|object| object.id);
    if objects.windows(2).any(|two| two[0].id == two[1].id) {
        return Err(Refused::Malformed("the number of an object"));
    }
    Ok(objects)
}

fn kind(c: &mut Cursor, format: u32, with_tree: bool, trees: &Trees) -> Result<(Kind, Option<Arc<Tree>>), Refused> {
    let class = c.i32()?;
    // Whether the type is stripped, and which of the file's scripts it is.
    c.skip(1 + 2)?;
    let script = if class == SCRIPTED { Some(hash(c)?) } else { None };
    let kind = Kind::new(class, hash(c)?);
    let kind = script.map_or(kind, |script| kind.of_script(script));
    if !with_tree {
        return Ok((kind, None));
    }
    let tree = trees.read(&kind, c, format)?;
    if format >= DEPENDENT {
        c.list(4)?;
    }
    Ok((kind, Some(tree)))
}

fn hash(c: &mut Cursor) -> Result<Hash128, Refused> {
    c.array().map(Hash128)
}

fn text<'a>(c: &mut Cursor<'a>) -> Result<&'a str, Refused> {
    std::str::from_utf8(c.until_null()?).map_err(|_| Refused::Malformed("a string"))
}
