// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use urtext_cursor::Refused;
use urtext_trees::Struct;

use crate::fields::Needs;

/// What draws the surfaces of materials (`Shader`). Its compiled programs are not read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Shader<'v> {
    /// The name that its author gave it (`Universal Render Pipeline/Lit`). The name of the object itself is often empty.
    pub name: &'v str,
}

impl<'v> Shader<'v> {
    /// The numbers of the classes that [`Shader::read`] reads.
    pub const CLASSES: &'static [i32] = &[48];

    /// Reads `object` as a shader. Returns `None` if it is of another class.
    pub fn read(object: &Struct<'v>) -> Result<Option<Shader<'v>>, Refused> {
        if object.type_name() != "Shader" {
            return Ok(None);
        }
        Ok(Some(Shader { name: object.part("m_ParsedForm")?.text("m_Name")? }))
    }
}
