// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use read_at::{Ahead, ReadAt};
use urtext_archive::{Archive, Contents, Unpacker};
use urtext_cursor::{sealed, Ranges, Refused};
use urtext_scrambled::ScrambleTables;
use urtext_serialized::{Object, SerializedFile};
use urtext_trees::{Hash128, Kind, Reference, Tree, Trees, Value};

use super::page::{FORM, MARK};
use super::{named, Page, Wanted};
use crate::files::{each_archive, WINDOW};

const ASSET_BUNDLE: i32 = 142;
// The first bytes of an object that are read for its name.
const FIRST: usize = 256;
// The files of raw data that the engine keeps beside its serialized files.
const RAW: [&str; 2] = [".resS", ".resource"];

// The tables of a page, while it is written.
#[derive(Default)]
pub(crate) struct Draft {
    // The kinds of which no file held a tree, each with what was used instead.
    lacked: BTreeMap<Kind, Hash128>,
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
        let mut contents = Contents::new(archive, source, unpacker);
        for entry in archive.entries() {
            if entry.is_serialized() {
                let mut member = contents.member(entry);
                match SerializedFile::read(&mut member, trees) {
                    Ok(file) => self.assets(&file, &mut member, wanted, trees)?,
                    // It may read the next time, and must not be saved as a file that does not.
                    Err(Refused::Io(why)) => return Err(Refused::Io(why)),
                    Err(_) => self.unread.extend(self.count().to_le_bytes()),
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

    // An object that is damaged is listed without its name, and a bundle that is gives no paths. Only a failing source is an
    // error.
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
        while undamaged(source.range(held.at, first.min(size), bytes))? {
            match tree.name_in(bytes) {
                Err(Refused::Short) if first < size => first = first.saturating_mul(16),
                read => {
                    self.text.push_str(read.ok().flatten().unwrap_or_default());
                    break;
                }
            }
        }
        Ok(())
    }

    fn tree(&mut self, file: &SerializedFile, held: &Object, trees: &Trees) -> Option<Arc<Tree>> {
        let kind = file.kinds()[held.kind as usize];
        if let Some(instead) = Some(held.kind).filter(|&kind| !file.is_own(kind)).and_then(|_| trees.instead(&kind)) {
            self.lacked.insert(kind, instead);
        }
        file.tree(held.kind, trees).ok()
    }

    fn paths(&mut self, file: &SerializedFile, source: &mut dyn Ranges, trees: &Trees) -> Result<HashMap<i64, String>, Refused> {
        let (mut paths, mut bytes) = (HashMap::new(), Vec::new());
        for held in stored(file, |held| file.kinds()[held.kind as usize].class == ASSET_BUNDLE) {
            let Some(tree) = self.tree(file, held, trees) else { continue };
            if !undamaged(source.range(held.at, held.size as usize, &mut bytes))? {
                continue;
            }
            let Ok(bundle) = tree.object(&bytes) else { continue };
            let Some(Value::Array(all)) = bundle.get("m_Container") else { continue };
            for pair in all {
                let Value::Struct(pair) = pair else { break };
                let (Some(Value::Text(path)), Some(Value::Struct(info))) = (pair.get("first"), pair.get("second")) else { break };
                if let Some(Value::Object(Some(Reference { file: 0, id }))) = info.get("asset") {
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
        let (mut classes, mut lacked) = (Vec::new(), Vec::new());
        wanted.classes.iter().for_each(|class| classes.extend(class.to_le_bytes()));
        self.lacked.iter().for_each(|(kind, instead)| lacked.extend([&kind.to_bytes()[..], &instead.0].concat()));
        let tables = [
            (&classes[..], 4),
            (&lacked, Page::LACKED),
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

fn undamaged(read: Result<(), Refused>) -> Result<bool, Refused> {
    match read {
        Err(Refused::Io(why)) => Err(Refused::Io(why)),
        read => Ok(read.is_ok()),
    }
}
