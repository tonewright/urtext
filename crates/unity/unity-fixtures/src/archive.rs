// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use urtext_block_fixtures::Packing;

use crate::Serialized;

/// An archive.
#[derive(Clone, Debug)]
pub struct Archive {
    /// The version of its format, 6 to 8.
    pub version: u32,
    /// The codec of its blocks and of its list, or none.
    pub packing: Option<Packing>,
    /// The blocks that are not packed, by number.
    pub raw: Vec<usize>,
    /// The number of bytes in each block but the last.
    pub block: usize,
    /// Whether its list comes after its blocks.
    pub list_last: bool,
    /// Whether it is padded where its version need not be: after the head in version 6, after the list in others.
    pub padded: bool,
    /// Whether the list names the last file first.
    pub backwards: bool,
    /// Its files: the name and the bytes of each. A name without a dot is that of a serialized file.
    pub files: Vec<(&'static str, Vec<u8>)>,
}

impl Default for Archive {
    fn default() -> Self {
        Archive { version: 7, packing: Some(Packing::Lz4), raw: Vec::new(), block: 1 << 17, list_last: false, padded: true, backwards: false, files: Vec::new() }
    }
}

impl Archive {
    /// Returns an archive with `files`, packed in LZ4.
    pub fn of(files: Vec<(&'static str, Vec<u8>)>) -> Archive {
        Archive { files, ..Archive::default() }
    }

    /// Returns an archive with the file of [`Serialized::hats`], and one of the bytes `data`.
    pub fn hats(packing: Option<Packing>, data: &[u8]) -> Archive {
        Archive { packing, block: 256, files: vec![("CAB-1", Serialized::hats(21).bytes()), ("CAB-1.resS", data.to_vec())], ..Archive::default() }
    }

    // The bytes of the files, one after another.
    pub(crate) fn content(&self) -> Vec<u8> {
        self.files.iter().flat_map(|file| &file.1).copied().collect()
    }

    /// Returns the archive's bytes.
    pub fn bytes(&self) -> Vec<u8> {
        let codec = match self.packing {
            None => 0u16,
            Some(Packing::Lzma) => 1,
            Some(Packing::Lz4) => 3,
            Some(other) => panic!("Unity packs nothing in {other:?}"),
        };
        let pack = |bytes: &[u8]| self.packing.map_or(bytes.to_vec(), |packing| packing.pack(bytes));
        let blocks: Vec<_> = self.content().chunks(self.block).enumerate().map(|(n, block)| match self.raw.contains(&n) {
            true => (block.len() as u32, 0, block.to_vec()),
            false => (block.len() as u32, codec, pack(block)),
        }).collect();
        let mut list = vec![0; 16];
        list.extend((blocks.len() as u32).to_be_bytes());
        for (size, codec, packed) in &blocks {
            list.extend([size.to_be_bytes(), (packed.len() as u32).to_be_bytes()].concat());
            list.extend(codec.to_be_bytes());
        }
        list.extend((self.files.len() as u32).to_be_bytes());
        let mut at = 0u64;
        let mut files: Vec<_> = self.files.iter().map(|(name, bytes)| {
            let file = [&at.to_be_bytes()[..], &(bytes.len() as u64).to_be_bytes(), &if name.contains('.') { 0u32 } else { 4 }.to_be_bytes(), name.as_bytes(), &[0]].concat();
            at += bytes.len() as u64;
            file
        }).collect();
        if self.backwards {
            files.reverse();
        }
        list.extend(files.concat());
        let (size, list) = (list.len() as u32, pack(&list));
        let blocks: Vec<u8> = blocks.into_iter().flat_map(|block| block.2).collect();
        let padded_list = self.padded && self.version > 6;
        let flags = u32::from(codec) | 0x40 | u32::from(self.list_last) << 7 | u32::from(padded_list) << 9;
        let mut out = [&b"UnityFS\0"[..], &self.version.to_be_bytes(), b"5.x.x\0", b"2019.4.41f1\0"].concat();
        let (length, pad) = (out.len(), |out: &mut Vec<u8>, needed| if needed { out.resize(out.len().next_multiple_of(16), 0) });
        out.extend([0; 8]);
        out.extend([list.len() as u32, size, flags].map(u32::to_be_bytes).concat());
        pad(&mut out, self.padded || self.version > 6);
        if self.list_last {
            out.extend([blocks, list].concat());
        } else {
            out.extend(list);
            pad(&mut out, padded_list);
            out.extend(blocks);
        }
        let len = out.len() as u64;
        out[length..length + 8].copy_from_slice(&len.to_be_bytes());
        out
    }
}
