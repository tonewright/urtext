// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::cmp::Reverse;
use std::collections::HashMap;

use crc32fast::Hasher;

use crate::Pose;

// What `joints_of` may spend on roots that turn out wrong, as the bytes of names that it hashes. A joint or a hash costs as
// much as a few of those. A scene of 400,000 joints still has some twenty tries.
const MOST_WORK: usize = 1 << 28;
const EACH: usize = 16;

/// An object of a scene or a model that moves with its parent.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Joint {
    /// The object's name.
    pub name: String,
    /// The index of its parent in the skeleton, or `None` for a root.
    pub parent: Option<u32>,
    /// Where the file places it.
    pub pose: Pose,
}

/// Some joints of a scene or a model, and all that lie above them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Skeleton {
    joints: Vec<Joint>,
}

impl Skeleton {
    /// The joints, parents before children.
    pub fn joints(&self) -> &[Joint] {
        &self.joints
    }

    /// Adds a joint and returns its index. Returns `None` if `parent` is not the index of one that was added before.
    pub fn add(&mut self, name: String, parent: Option<u32>, pose: Pose) -> Option<u32> {
        let index = u32::try_from(self.joints.len()).ok().filter(|&index| parent.is_none_or(|parent| parent < index))?;
        self.joints.push(Joint { name, parent, pose });
        Some(index)
    }

    /// Returns the joint of each bone of a mesh, by its [hashes](crate::Mesh::bone_hashes). `None` for a bone that is not among
    /// the joints. Of two joints of one path, it is the first.
    ///
    /// A path begins below the root of the model, which may be any joint that has others below it. This takes the joint below
    /// which the most bones are found, and the one with the most joints below it if several find as many. If no bone is found
    /// below any, neither is the root.
    pub fn joints_of(&self, hashes: &[u32]) -> Vec<Option<u32>> {
        let mut below = vec![0_u32; self.joints.len()];
        for (n, parent) in self.joints.iter().enumerate().rev().filter_map(|(n, joint)| Some((n, joint.parent? as usize))) {
            below[parent] += below[n] + 1;
        }
        let mut roots: Vec<_> = (0..self.joints.len()).filter(|&n| below[n] > 0).collect();
        roots.sort_by_key(|&n| Reverse(below[n]));
        let mut asked = HashMap::new();
        for &hash in hashes.iter().filter(|&&hash| hash != 0) {
            let next = asked.len();
            asked.entry(hash).or_insert(next);
        }
        let work = self.joints.iter().map(|joint| joint.name.len() + EACH).sum::<usize>() + asked.len() * EACH;
        let (mut best, mut most) = (None, 0);
        for root in roots.into_iter().take(1 + MOST_WORK / work.max(1)) {
            if most == asked.len() || below[root] as usize <= most {
                break;
            }
            let found = self.found(root, &asked);
            let count = found.iter().flatten().count();
            if count > most {
                (best, most) = (Some((root, found)), count);
            }
        }
        let Some((root, found)) = best else { return vec![None; hashes.len()] };
        // The path of the root itself is empty, and so is 0 its hash.
        hashes.iter().map(|hash| if *hash == 0 { Some(root as u32) } else { found[asked[hash]] }).collect()
    }

    // Returns the first joint below `root` for each hash, at the place that `asked` gives it.
    fn found(&self, root: usize, asked: &HashMap<u32, usize>) -> Vec<Option<u32>> {
        let (mut paths, mut found) = (vec![None; self.joints.len()], vec![None; asked.len()]);
        for (n, joint) in self.joints.iter().enumerate().skip(root + 1) {
            let Some(parent) = joint.parent.map(|parent| parent as usize) else { continue };
            let mut path = match &paths[parent] {
                _ if parent == root => Hasher::new(),
                None => continue,
                Some(above) => {
                    let mut path = Hasher::new_with_initial(*above);
                    path.update(b"/");
                    path
                }
            };
            path.update(joint.name.as_bytes());
            let hash = path.finalize();
            paths[n] = Some(hash);
            if let Some(&place) = asked.get(&hash) {
                found[place].get_or_insert(n as u32);
            }
        }
        found
    }
}
