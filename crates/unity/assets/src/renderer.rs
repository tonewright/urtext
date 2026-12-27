// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use urtext_cursor::Refused;
use urtext_trees::{Reference, Struct};

use crate::fields::Needs;

/// What draws a mesh that bones move (`SkinnedMeshRenderer`). It ties the mesh to its materials and its bones.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct SkinnedRenderer {
    /// The [`GameObject`](crate::GameObject) that it draws, which has its name.
    pub object: Option<Reference>,
    /// The mesh. `None` if the game sets it while it runs.
    pub mesh: Option<Reference>,
    /// The material of each section of the mesh.
    pub materials: Vec<Option<Reference>>,
    /// The bones, each a [`Transform`](crate::Transform), in the order of the mesh's bones. If the game sets the mesh, that of its own bones may
    /// differ: match them by the hashes of their paths.
    pub bones: Vec<Option<Reference>>,
    /// The bone above the others.
    pub root_bone: Option<Reference>,
}

impl SkinnedRenderer {
    /// The numbers of the classes that [`SkinnedRenderer::read`] reads.
    pub const CLASSES: &[i32] = &[137];

    /// Reads `object` as a renderer. Returns `None` if it is of another class.
    pub fn read(object: &Struct) -> Result<Option<SkinnedRenderer>, Refused> {
        if object.type_name() != "SkinnedMeshRenderer" {
            return Ok(None);
        }
        Ok(Some(SkinnedRenderer {
            object: object.reference("m_GameObject")?,
            mesh: object.reference("m_Mesh")?,
            materials: object.references("m_Materials")?,
            bones: object.references("m_Bones")?,
            root_bone: object.reference("m_RootBone")?,
        }))
    }
}
