// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt;
use read_at::ReadAt;
use urtext_mounted::{ChunkId, Mounted, Ranges, Reader, Refused};
use urtext_shaders::ShaderCode;

/// A shader library among a game's files, which [`ShaderLibrary::read`](crate::shaders::ShaderLibrary::read) and
/// [`ShaderLibrary::fetch`](crate::shaders::ShaderLibrary::fetch) take. A pak's library holds its code after its list
/// of shaders; a container keeps the code in chunks of its own.
pub struct Shaders<'w, S> {
    files: &'w Mounted<S>,
    path: &'w str,
    size: u64,
    reader: &'w mut Reader,
}

impl<S> fmt::Debug for Shaders<'_, S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Shaders").field("path", &self.path).field("len", &self.size).finish_non_exhaustive()
    }
}

impl<'w, S: ReadAt> Shaders<'w, S> {
    pub(crate) fn of(files: &'w Mounted<S>, path: &'w str, reader: &'w mut Reader) -> Result<Option<Self>, Refused> {
        let size = files.member(path, reader)?.map(|member| member.len());
        Ok(size.map(|size| Shaders { files, path, size, reader }))
    }
}

impl<S: ReadAt> Ranges for Shaders<'_, S> {
    fn len(&self) -> u64 {
        self.size
    }

    fn range(&mut self, from: u64, len: usize, out: &mut Vec<u8>) -> Result<(), Refused> {
        self.files.member(self.path, self.reader)?.ok_or(Refused::Short)?.range(from, len, out)
    }
}

impl<S: ReadAt> ShaderCode for Shaders<'_, S> {
    fn group(&mut self, id: &ChunkId, out: &mut Vec<u8>) -> Result<(), Refused> {
        match self.files.chunk(id, self.reader, out)? {
            true => Ok(()),
            false => Err(Refused::Malformed("the chunk of a group of shaders, which no mounted container holds,")),
        }
    }
}
