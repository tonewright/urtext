// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use aes::cipher::{BlockCipherEncrypt, KeyInit};
use aes::Aes256;

use crate::{codec_name, Packing, W};

const BLOCK: usize = 0x1000;
const MAGIC: u32 = 0x5a6f_12e1;

/// The key that encrypted fixtures use.
pub const KEY: [u8; 32] = [7; 32];
/// A key that opens no fixture.
pub const OTHER: [u8; 32] = [9; 32];

/// A file in a pak.
pub struct File {
    /// The file's path, with at least one folder (`Game/T.uasset`).
    pub path: &'static str,
    /// The file's bytes.
    pub data: Vec<u8>,
    /// Whether it is stored in compressed blocks.
    pub compressed: bool,
    /// How much of the file is encrypted: 0 for all, 1 for the first 2 MB, 2 for the first 2 KB, 4 for nothing. `None`
    /// is a file not encrypted. Only a reordered entry states this, so use 0 otherwise.
    pub encrypted: Option<u8>,
}

/// A pak, and where its files lie in it.
pub struct Built {
    /// The pak's bytes.
    pub bytes: Vec<u8>,
    /// The offset of each file's stored bytes, in the order the files were given.
    pub data_at: Vec<u64>,
}

/// How to write a pak. The default is version 11 with Oodle blocks and no encryption.
pub struct Layout<'k> {
    /// The version. Versions 5 to 9 have one index with a record for each file, and 10 to 12 have encoded entries.
    pub version: u32,
    /// How many codec names the footer has room for, from version 8 on: 4 in Unreal 4.22, and 5 later.
    pub names: usize,
    /// The codec of the compressed files.
    pub packing: Packing,
    /// The key that encrypts the indexes and the encrypted files, if any.
    pub key: Option<&'k [u8; 32]>,
    /// Whether the index is not encrypted, though there is a key.
    pub plain_index: bool,
    /// Whether encoded entries are a modified engine's: their bits in another order, the size first, and a byte that
    /// says how much of the file is encrypted.
    pub reordered: bool,
}

impl Default for Layout<'_> {
    fn default() -> Self {
        Layout { version: 11, names: 5, packing: Packing::Oodle, key: None, plain_index: false, reordered: false }
    }
}

impl<'k> Layout<'k> {
    fn index_key(&self) -> Option<&'k [u8; 32]> {
        self.key.filter(|_| !self.plain_index)
    }
}

struct Lying {
    offset: u64,
    header: u64,
    blocks: Vec<u64>,
}

/// Returns a pak that holds `files`, each in a directory entry of its own: version 11, or 12 if `reordered`. `key`
/// encrypts the indexes.
pub fn pak(files: &[File], reordered: bool, key: Option<&[u8; 32]>) -> Built {
    pak_deleting(files, &[], reordered, key)
}

/// Returns a [`pak`] that also marks the paths of `deleted` as deleted, as a patch does.
pub fn pak_deleting(files: &[File], deleted: &[&str], reordered: bool, key: Option<&[u8; 32]>) -> Built {
    pak_as(files, deleted, &Layout { version: if reordered { 12 } else { 11 }, key, reordered, ..Layout::default() })
}

/// Returns a pak written as `layout` says, which marks the paths of `deleted` as deleted.
pub fn pak_as(files: &[File], deleted: &[&str], layout: &Layout) -> Built {
    let mut pak = W::default();
    let lying: Vec<Lying> = files.iter().map(|file| lay(&mut pak, file, layout)).collect();
    let (index_at, index) = match layout.version {
        ..10 => (pak.at(), records(files, deleted, &lying, layout)),
        _ => encoded(&mut pak, files, deleted, &lying, layout),
    };
    pak.0.extend(&index);
    if layout.version >= 7 {
        pak.zeros(16);
    }
    pak.u8(layout.index_key().is_some() as u8).u32(MAGIC).u32(layout.version).u64(index_at).u64(index.len() as u64).zeros(20);
    if layout.version == 9 {
        pak.u8(0);
    }
    if layout.version >= 8 {
        let mut names = vec![0u8; 32 * layout.names];
        names[..codec_name(layout.packing).len()].copy_from_slice(codec_name(layout.packing).as_bytes());
        pak.0.extend(names);
    }
    Built { bytes: pak.0, data_at: lying.iter().map(|lying| lying.offset + lying.header).collect() }
}

// A codec is a flag before version 8, and later the index of its name plus 1, in one byte in Unreal 4.22.
fn method(w: &mut W, compressed: bool, layout: &Layout) {
    let flag = match layout.packing {
        Packing::Zlib => 1,
        Packing::Gzip => 2,
        _ => 4,
    };
    match layout.version {
        ..8 => _ = w.u32(if compressed { flag } else { 0 }),
        8 if layout.names == 4 => _ = w.u8(compressed as u8),
        _ => _ = w.u32(compressed as u32),
    }
}

fn record(w: &mut W, file: &File, offset: u64, blocks: &[u64], header: u64, layout: &Layout) {
    w.u64(offset).u64(blocks.iter().sum()).u64(file.data.len() as u64);
    method(w, file.compressed, layout);
    w.zeros(20);
    if file.compressed {
        w.u32(blocks.len() as u32);
        let mut at = header;
        for &len in blocks {
            w.u64(at).u64(at + len);
            at += if file.encrypted.is_some() { len.next_multiple_of(16) } else { len };
        }
    }
    w.u8(file.encrypted.is_some() as u8).u32(if file.compressed { BLOCK as u32 } else { 0 });
}

fn lay(pak: &mut W, file: &File, layout: &Layout) -> Lying {
    let offset = pak.at();
    let encrypted = file.encrypted.is_some();
    let mut left = match file.encrypted {
        Some(0) | None => u64::MAX,
        Some(1) => 0x20_0000,
        Some(2) => 0x800,
        Some(_) => 0,
    };
    let mut runs: Vec<Vec<u8>> = if file.compressed { file.data.chunks(BLOCK).map(|chunk| layout.packing.pack(chunk)).collect() } else { vec![file.data.clone()] };
    let blocks: Vec<u64> = runs.iter().map(|run| run.len() as u64).collect();
    let mut sized = W::default();
    record(&mut sized, file, 0, &blocks, 0, layout);
    let header = sized.at();
    record(pak, file, 0, &blocks, header, layout);
    for run in &mut runs {
        let padded = run.len().next_multiple_of(16);
        if encrypted {
            let cut = match left > run.len() as u64 {
                true => {
                    run.resize(padded, 0);
                    padded
                }
                false => left as usize,
            };
            encrypt(layout.key.expect("a key for an encrypted file"), &mut run[..cut]);
            left = left.saturating_sub(padded as u64);
        }
        pak.0.extend(&run[..]);
        if encrypted {
            pak.zeros(padded - run.len());
        }
    }
    Lying { offset, header, blocks }
}

fn records(files: &[File], deleted: &[&str], lying: &[Lying], layout: &Layout) -> Vec<u8> {
    let mut index = W::default();
    index.fstring("../../../").i32((files.len() + deleted.len()) as i32);
    for (file, lying) in files.iter().zip(lying) {
        index.fstring(file.path);
        record(&mut index, file, lying.offset, &lying.blocks, lying.header, layout);
    }
    for path in deleted {
        index.fstring(path).zeros(24);
        method(&mut index, false, layout);
        index.zeros(20).u8(2).u32(0);
    }
    sealed(index.0, layout.index_key())
}

fn encoded(pak: &mut W, files: &[File], deleted: &[&str], lying: &[Lying], layout: &Layout) -> (u64, Vec<u8>) {
    let (mut encoded, mut places) = (W::default(), Vec::new());
    for (file, Lying { offset, blocks, .. }) in files.iter().zip(lying) {
        let encrypted = file.encrypted.is_some();
        let count = if file.compressed { blocks.len() as u32 } else { 0 };
        let bits = 1 << 31 | 1 << 30 | 1 << 29 | (BLOCK as u32 >> 11) | count << 6 | (encrypted as u32) << 22 | (file.compressed as u32) << 23;
        places.push(encoded.at() as i32);
        if layout.reordered {
            let raw = (bits & 0x3f) << 16 | (bits >> 6) & 0xffff | (bits & 1 << 22) << 6 | ((bits >> 23) & 0x3f) << 22 | ((bits >> 29) & 3) << 30 | ((bits >> 31) & 1) << 29;
            encoded.u32(raw).u8(file.encrypted.unwrap_or(4)).u32(file.data.len() as u32).u32(*offset as u32);
        } else {
            encoded.u32(bits).u32(*offset as u32).u32(file.data.len() as u32);
        }
        if file.compressed {
            encoded.u32(blocks.iter().sum::<u64>() as u32);
            if count > 1 || encrypted {
                blocks.iter().for_each(|&len| _ = encoded.u32(len as u32));
            }
        }
    }
    let mut directory = W::default();
    directory.i32((files.len() + deleted.len()) as i32);
    for (path, at) in files.iter().map(|file| file.path).zip(places).chain(deleted.iter().map(|path| (*path, i32::MIN))) {
        let (folder, name) = path.rsplit_once('/').expect("a path in a folder");
        directory.fstring(&format!("/{folder}/")).i32(1);
        // Unreal 5's version 12 ends a file's name without a zero. The version 12 with reordered entries came before
        // that.
        if layout.version == 12 && !layout.reordered {
            directory.i32(name.len() as i32).0.extend(name.as_bytes());
        } else {
            directory.fstring(name);
        }
        directory.i32(at);
    }
    let directory = sealed(directory.0, layout.index_key());
    let directory_at = pak.at();
    pak.0.extend(&directory);
    let mut primary = W::default();
    primary.fstring("../../../").i32(files.len() as i32).u64(0).u32(0).u32(1).u64(directory_at).u64(directory.len() as u64).zeros(20);
    primary.i32(encoded.0.len() as i32).0.extend(&encoded.0);
    primary.i32(0);
    (pak.at(), sealed(primary.0, layout.index_key()))
}

fn encrypt(key: &[u8; 32], bytes: &mut [u8]) {
    let cipher = Aes256::new(key.into());
    for block in bytes.as_chunks_mut::<16>().0 {
        cipher.encrypt_block(block.into());
    }
}

pub(crate) fn sealed(mut bytes: Vec<u8>, key: Option<&[u8; 32]>) -> Vec<u8> {
    if let Some(key) = key {
        bytes.resize(bytes.len().next_multiple_of(16), 0);
        encrypt(key, &mut bytes);
    }
    bytes
}
