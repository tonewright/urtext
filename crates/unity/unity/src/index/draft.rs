// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

use read_at::{Ahead, ReadAt};
use urtext_archive::{Archive, Unpacker};
use urtext_assets::AssetBundle;
use urtext_cursor::{Ranges, Refused};
use urtext_sealed::sealed;
use urtext_scrambled::ScrambleTables;
use urtext_serialized::{Object, SerializedFile};
use urtext_trees::{Missed, Reference, Tree, Trees};

use super::page::{FORM, MARK};
use super::{named, Page, Wanted};
use crate::files::{each_archive, WINDOW};

// The first bytes of an object that are read for its name, the first field of most classes. If it does not end in
// them, `MORE` times as many are read, so that a name far in takes few reads.
const FIRST: usize = 256;
const MORE: usize = 16;
// The files of raw data that the engine keeps beside its serialized files.
const RAW: [&str; 2] = [".resS", ".resource"];

// The tables of a page, while it is written.
#[derive(Default)]
pub(crate) struct Draft {
    missed: BTreeSet<Missed>,
    unread: Vec<u8>,
    archives: Vec<u8>,
    files: Vec<u8>,
    assets: Vec<u8>,
    text: String,
}

impl Page {
    // `Indexer::page` says what it does.
    pub(crate) fn read(name: &str, source: &dyn ReadAt, wanted: &Wanted, tables: Option<&ScrambleTables>, trees: &Trees, unpacker: &mut Unpacker) -> Result<Page, Refused> {
        let (source, mut draft): (&dyn ReadAt, _) = (&Ahead::new(source, WINDOW), Draft::default());
        let read = each_archive(source, tables, unpacker, &mut |archive, unpacker| draft.archive(&archive, source, wanted, trees, unpacker));
        let loose = match read {
            Ok(()) => "",
            Err(Refused::Magic) if name.is_empty() => return Err(Refused::Malformed("the name of a file")),
            Err(Refused::Magic) => {
                if !RAW.iter().any(|end| name.ends_with(end)) {
                    draft.assets(&SerializedFile::read(&mut &source, trees)?, &mut &source, wanted, trees)?;
                }
                draft.file(name);
                name
            }
            Err(why) => return Err(why),
        };
        // It is checked as any saved page is, so that both are read in one way.
        Page::saved(draft.sealed(source.len(), loose, wanted)?)
    }
}

impl Draft {
    fn count(&self) -> u32 {
        (self.files.len() / Page::FILE) as u32
    }

    fn archive(&mut self, archive: &Archive, source: &dyn ReadAt, wanted: &Wanted, trees: &Trees, unpacker: &mut Unpacker) -> Result<(), Refused> {
        for entry in archive.entries() {
            if entry.is_serialized() {
                let mut member = entry.open(source, unpacker);
                match undamaged(SerializedFile::read(&mut member, trees))? {
                    Some(file) => self.assets(&file, &mut member, wanted, trees)?,
                    None => self.unread.extend(self.count().to_le_bytes()),
                }
            }
            self.file(entry.path());
        }
        self.archives.extend(archive.place().start.to_le_bytes());
        self.archives.extend(self.count().to_le_bytes());
        Ok(())
    }

    // The assets added since the last file are this one's.
    fn file(&mut self, name: &str) {
        self.files.extend(named::hash(name).to_le_bytes());
        self.files.extend(((self.assets.len() / Page::ASSET) as u32).to_le_bytes());
    }

    // An object that is damaged is listed without its name, and a bundle that is gives no paths.
    fn assets(&mut self, file: &SerializedFile, source: &mut dyn Ranges, wanted: &Wanted, trees: &Trees) -> Result<(), Refused> {
        let kinds: Vec<_> = file.kinds().iter().map(|kind| wanted.has(kind.class)).collect();
        let paths = if wanted.paths { self.paths(file, source, trees)? } else { HashMap::new() };
        let (mut known, mut bytes) = (vec![None; kinds.len()], Vec::new());
        for held in stored(file, |held| kinds[held.kind as usize] || paths.contains_key(&held.id)) {
            let tree = known[held.kind as usize].get_or_insert_with(|| self.tree(file, held, trees).filter(|tree| tree.is_named()));
            if let Some(tree) = tree {
                self.name(tree, held, source, &mut bytes)?;
            }
            let name = self.text.len();
            self.text.push_str(paths.get(&held.id).map_or("", String::as_str));
            self.assets.extend(held.id.to_le_bytes());
            self.assets.extend(file.kinds()[held.kind as usize].class.to_le_bytes());
            [name, self.text.len()].iter().for_each(|&end| self.assets.extend((end as u32).to_le_bytes()));
        }
        Ok(())
    }

    fn name(&mut self, tree: &Tree, held: &Object, source: &mut dyn Ranges, bytes: &mut Vec<u8>) -> Result<(), Refused> {
        let (size, mut first) = (held.size as usize, FIRST);
        while undamaged(source.range(held.at, first.min(size), bytes))?.is_some() {
            match tree.name_in(bytes) {
                Err(Refused::Short) if first < size => first = first.saturating_mul(MORE),
                read => {
                    self.text.push_str(read.ok().flatten().unwrap_or_default());
                    break;
                }
            }
        }
        Ok(())
    }

    fn tree(&mut self, file: &SerializedFile, held: &Object, trees: &Trees) -> Option<Arc<Tree>> {
        let (tree, missed) = file.look_up(held.kind, trees);
        self.missed.extend(missed);
        tree
    }

    fn paths(&mut self, file: &SerializedFile, source: &mut dyn Ranges, trees: &Trees) -> Result<HashMap<i64, String>, Refused> {
        let (mut paths, mut bytes) = (HashMap::new(), Vec::new());
        for held in stored(file, |held| AssetBundle::CLASSES.contains(&file.kinds()[held.kind as usize].class)) {
            let Some(tree) = self.tree(file, held, trees) else { continue };
            if undamaged(source.range(held.at, held.size as usize, &mut bytes))?.is_none() {
                continue;
            }
            let Ok(Some(bundle)) = tree.object(&bytes).and_then(|object| AssetBundle::read(&object)) else { continue };
            for (path, asset) in bundle.assets().map_while(Result::ok) {
                if let Some(Reference { file: 0, id }) = asset {
                    paths.entry(id).or_insert_with(|| path.to_string());
                }
            }
        }
        Ok(paths)
    }

    fn sealed(self, len: u64, loose: &str, wanted: &Wanted) -> Result<Vec<u8>, Refused> {
        // The ends of names and paths are written in four bytes each.
        if i32::try_from(self.text.len()).is_err() {
            return Err(Refused::unsupported("a file with more than 2 GB of names"));
        }
        let (mut classes, mut missed) = (Vec::new(), Vec::new());
        wanted.classes.iter().for_each(|class| classes.extend(class.to_le_bytes()));
        self.missed.iter().for_each(|note| missed.extend(note.to_bytes()));
        let tables = [
            (&classes[..], 4),
            (&missed, Missed::SIZE),
            (loose.as_bytes(), 1),
            (&self.unread, 4),
            (&self.archives, Page::ARCHIVE),
            (&self.files, Page::FILE),
            (&self.assets, Page::ASSET),
            (self.text.as_bytes(), 1),
        ];
        Ok(sealed(MARK, FORM, |body| {
            body.extend(len.to_le_bytes());
            body.push(wanted.paths.into());
            for (rows, size) in tables {
                body.extend(((rows.len() / size) as u32).to_le_bytes());
                body.extend(rows);
            }
        }))
    }
}

// Returns objects in the order they are stored, not of their numbers. A small file can hold many in each of two large
// blocks, and each step from one block to the other decodes a whole one.
fn stored(file: &SerializedFile, asked: impl Fn(&Object) -> bool) -> Vec<&Object> {
    let mut objects: Vec<_> = file.objects().iter().filter(|held| asked(held)).collect();
    objects.sort_unstable_by_key(|held| held.at);
    objects
}

// Returns `None` for what is damaged. A source that fails is an error, as it may read the next time, and its page must not be
// saved without what it holds.
fn undamaged<T>(read: Result<T, Refused>) -> Result<Option<T>, Refused> {
    match read {
        Err(Refused::Io(why)) => Err(Refused::Io(why)),
        read => Ok(read.ok()),
    }
}
