// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::{HashMap, HashSet};

use read_at::ReadAt;
use urtext_assets::{GameObject, Skeleton, Transform};
use urtext_cursor::Refused;
use urtext_trees::Reference;

use crate::game::Copies;
use crate::{FileId, Game, Opened, Worker};

// More than the files that one renderer's bones lie in. Each is kept open until all bones are read.
const MOST_FILES: usize = 64;
// Many times what the blocks of a skeleton hold. A file of a few KB can hold two blocks, each too large to be kept beside the
// other, and have every joint read from both.
const MOST_DECODED: u64 = 1 << 30;

/// The skeleton that moves a mesh.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Rig {
    /// The bones and all joints above them.
    pub skeleton: Skeleton,
    /// The joint of each bone. `None` for one that refers to no object, or to one that no file of the game holds.
    pub joints: Vec<Option<u32>>,
}

impl<S: ReadAt> Game<S> {
    /// Reads the [`Transform`] objects that `bones` refer to in an object of `from`, such as those of a
    /// [`SkinnedRenderer`](crate::SkinnedRenderer), and every one above them.
    ///
    /// Fails with [`Refused::Malformed`] if a joint lies in itself or in one of another file, or if two place one object, and with
    /// [`Refused::Unsupported`] if the bones lie in more than 64 files, or in packed blocks that take more than 1 GB to decode.
    pub fn skeleton(&self, from: &Opened, bones: &[Option<Reference>], worker: &mut Worker) -> Result<Rig, Refused> {
        self.skeleton_within(MOST_DECODED, from, bones, worker)
    }

    pub(crate) fn skeleton_within(&self, most: u64, from: &Opened, bones: &[Option<Reference>], worker: &mut Worker) -> Result<Rig, Refused> {
        self.holds(from)?;
        let mut reading = Reading { skeleton: Skeleton::default(), known: HashMap::new(), owners: HashSet::new(), most: worker.unpacker.decoded().saturating_add(most) };
        let (mut files, mut opened, mut joints) = (HashMap::<i32, Copies>::new(), 0, Vec::with_capacity(bones.len()));
        for bone in bones {
            let Some(bone) = *bone else {
                joints.push(None);
                continue;
            };
            let copies = files.entry(bone.file).or_default();
            opened -= copies.len();
            let file = self.holding(from, bone, copies, worker)?;
            opened += copies.len();
            if opened > MOST_FILES {
                return Err(Refused::unsupported("a skeleton of more than 64 files"));
            }
            joints.push(file.map(|file| self.climb(&file, bone.id, &mut reading, worker)).transpose()?);
        }
        Ok(Rig { skeleton: reading.skeleton, joints })
    }

    // Adds the transform numbered `id` and those above it, which lie in the same file.
    fn climb(&self, file: &Opened, id: i64, reading: &mut Reading, worker: &mut Worker) -> Result<u32, Refused> {
        let above_it = Refused::Malformed("a bone's parent");
        let (mut above, mut next, mut parent) = (Vec::new(), Some(id), None);
        while let Some(id) = next {
            match reading.known.get(&(file.id(), id)) {
                Some(None) => return Err(above_it),
                Some(joint) => {
                    parent = *joint;
                    break;
                }
                None => reading.known.insert((file.id(), id), None),
            };
            if worker.unpacker.decoded() > reading.most {
                return Err(Refused::unsupported("a skeleton in packed blocks of more than 1 GB"));
            }
            let transform = Transform::read(&self.load(file, id, worker)?.fields()?)?.ok_or(Refused::Malformed("a bone"))?;
            let owner = transform.object.filter(|owner| owner.file == 0 && reading.owners.insert((file.id(), owner.id))).ok_or(Refused::Malformed("a bone's object"))?;
            let owner = self.load(file, owner.id, worker)?;
            let name = GameObject::read(&owner.fields()?)?.ok_or(Refused::Malformed("a bone's object"))?.name.to_string();
            above.push((id, name, transform.pose));
            next = match transform.parent {
                Some(Reference { file: 0, id }) => Some(id),
                Some(_) => return Err(above_it),
                None => None,
            };
        }
        for (id, name, pose) in above.into_iter().rev() {
            parent = Some(reading.skeleton.add(name, parent, pose).ok_or(above_it.clone())?);
            reading.known.insert((file.id(), id), parent);
        }
        Ok(parent.expect("is the bone itself"))
    }
}

struct Reading {
    skeleton: Skeleton,
    // The joint of each transform, or `None` while those above it are read.
    known: HashMap<(FileId, i64), Option<u32>>,
    // The objects that have been placed. A small file could name one with a long name in every transform.
    owners: HashSet<(FileId, i64)>,
    // What the unpacker may have decoded.
    most: u64,
}
