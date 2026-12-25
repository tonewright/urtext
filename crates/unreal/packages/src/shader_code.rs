// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use urtext_cursor::{Cursor, Refused};

const END: u32 = u32::MAX;
const BUFFERS: u8 = b'u';

/// A texture register a shader binds from one of its uniform buffers: the buffer's name and the resource's index in it.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct TextureBind {
    /// The register.
    pub register: u32,
    /// The uniform buffer's name.
    pub buffer: String,
    /// The resource's index in it.
    pub resource: u32,
}

/// The textures a library's shader binds from its uniform buffers, read from `head`, the resource table Unreal writes
/// before the shader's container, its buffers named by the `u` entry of `tail`, the optional data written after it.
pub fn texture_binds(head: &[u8], tail: &[u8]) -> Result<Vec<TextureBind>, Refused> {
    let names = buffers(tail)?;
    let mut at = Cursor::new(head);
    at.u32()?;
    for _ in 0..3 {
        table(&mut at)?;
    }
    let layouts = table(&mut at)?.len();
    let textures = table(&mut at)?;
    if at.at() != head.len() {
        return Err(Refused::Layout("a shader's resource table ends before its container"));
    }
    let entries = textures.get(layouts..).ok_or(Refused::Layout("a texture map shorter than its buffers"))?;
    let bind = |entry: &u32| {
        let [register, low, high, buffer] = entry.to_le_bytes();
        let buffer = names.get(usize::from(buffer)).ok_or(Refused::Layout("a texture bound from a buffer the shader does not name"))?;
        Ok(TextureBind { register: register.into(), buffer: buffer.clone(), resource: u16::from_le_bytes([low, high]).into() })
    };
    entries.iter().filter(|entry| **entry != END).map(bind).collect()
}

/// The place among a material's inline shader map's textures ([`crate::InlineMap::textures`]) of the material resource
/// `resource` a bind names: each texture's resource is followed by its sampler's, so resource `2k` is texture `k`; none
/// for a sampler's.
pub fn parameter_of(resource: u32) -> Option<usize> {
    resource.is_multiple_of(2).then_some(resource as usize / 2)
}

fn table(at: &mut Cursor<'_>) -> Result<Vec<u32>, Refused> {
    let count = at.count()?;
    (0..count).map(|_| at.u32()).collect()
}

fn buffers(tail: &[u8]) -> Result<Vec<String>, Refused> {
    let mut at = Cursor::new(tail);
    while at.at() + 4 < tail.len() {
        let key = at.u8()?;
        let size = at.u32()? as usize;
        let data = at.take(size)?;
        if key == BUFFERS {
            let mut names = Cursor::new(data);
            let count = names.count()?;
            return (0..count).map(|_| names.named().map(|name| name.into_owned())).collect();
        }
    }
    Ok(Vec::new())
}
