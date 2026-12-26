// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use urtext_cursor::{Cursor, Refused};
use urtext_fields::Fields;

const END: u32 = u32::MAX;
const BUFFERS: u8 = b'u';

/// A texture that a shader takes from one of its uniform buffers.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct TextureBind {
    /// The texture register the shader reads it from.
    pub register: u32,
    /// The name of the uniform buffer.
    pub buffer: String,
    /// The index of the texture among the buffer's resources.
    pub resource: u32,
}

/// Returns the textures that a shader of Unreal 4 binds from its uniform buffers. `head` is the resource table before
/// the shader's bytecode, and `tail` the optional data after it, which names the buffers.
///
/// Fails with [`Refused::Malformed`] if `head` holds more than the table, or if `tail` does not name a buffer that is
/// used.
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
        return Err(Refused::Malformed("the length of a shader's resource table"));
    }
    let entries = textures.get(layouts..).ok_or(Refused::Malformed("the length of a shader's texture map"))?;
    let bind = |entry: &u32| {
        let [register, low, high, buffer] = entry.to_le_bytes();
        let buffer = names.get(usize::from(buffer)).ok_or(Refused::Malformed("the buffer a texture is bound from"))?;
        Ok(TextureBind { register: register.into(), buffer: buffer.clone(), resource: u16::from_le_bytes([low, high]).into() })
    };
    entries.iter().filter(|entry| **entry != END).map(bind).collect()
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
