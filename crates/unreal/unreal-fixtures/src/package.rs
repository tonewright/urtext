// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::{Tagged, W};

/// The name that marks a package whose mesh sections are four bytes longer.
pub const LONGER_SECTIONS: &str = "LongerSections";

/// The name map of every package that [`package`] makes.
pub const NAMES: [&str; 21] = [
    "None",
    "Texture2D",
    "OodleTextureStorageProviderFactory",
    "T_Skin",
    "BoolProperty",
    "SRGB",
    "PF_BC7",
    "Provider",
    "SkeletalMesh",
    "MorphTarget",
    "MI_Hair",
    "MI_Face",
    "Root",
    "Head",
    "bHasVertexColors",
    LONGER_SECTIONS,
    "/Game/Body/MI_Hair",
    "Tip",
    "MorphTargets",
    "ArrayProperty",
    "ObjectProperty",
];

/// The classes that every package of [`package`] imports first, from reference -1 on.
pub const CLASSES: [&str; 4] = ["Texture2D", "OodleTextureStorageProviderFactory", "SkeletalMesh", "MorphTarget"];

/// The reference to the material `MI_Hair`, whose package is imported just before it.
pub(crate) const MATERIAL: i32 = -(CLASSES.len() as i32) - 2;

/// The imports of every package that [`package`] makes.
pub const IMPORTS: [Import; 6] = [
    Import { class: "None", outer: 0, name: CLASSES[0] },
    Import { class: "None", outer: 0, name: CLASSES[1] },
    Import { class: "None", outer: 0, name: CLASSES[2] },
    Import { class: "None", outer: 0, name: CLASSES[3] },
    Import { class: "None", outer: 0, name: "/Game/Body/MI_Hair" },
    Import { class: "None", outer: -(CLASSES.len() as i32) - 1, name: "MI_Hair" },
];

/// Writes `name` as a reference into [`NAMES`].
pub fn name(w: &mut W, name: &str) {
    numbered(w, &NAMES, name);
}

/// Returns the index of `name` in [`NAMES`]. Panics if it is not there.
pub fn named(name: &str) -> u32 {
    NAMES.iter().position(|n| *n == name).expect("a fixture name") as u32
}

/// Renames [`LONGER_SECTIONS`] in a `.uasset`, so that mesh sections are read as the engine writes them.
pub fn without_longer_sections(uasset: &mut [u8]) {
    let at = uasset.windows(LONGER_SECTIONS.len()).position(|w| w == LONGER_SECTIONS.as_bytes()).expect("the fixture names it");
    uasset[at] = b'X';
}

/// Writes `name` as a reference into `names`. A name that is not listed must end in `_<n>`. It is split as the engine
/// does: the part before that, and the number `n + 1`.
pub fn numbered(w: &mut W, names: &[&str], name: &str) {
    let (text, number) = if names.contains(&name) { (name, 0) } else { parted(name) };
    let index = names.iter().position(|n| *n == text).expect("a fixture name");
    w.u32(index as u32).u32(number);
}

pub(crate) fn parted(name: &str) -> (&str, u32) {
    name.rsplit_once('_').and_then(|(stem, n)| Some((stem, n.parse::<u32>().ok()? + 1))).unwrap_or((name, 0))
}

/// An import of a package.
pub struct Import {
    /// The name of its class.
    pub class: &'static str,
    /// The reference to the import it lies in, from -1, or zero for a package.
    pub outer: i32,
    /// The import's name.
    pub name: &'static str,
}

/// An export of a package.
pub struct Export {
    /// The reference to its class, an import from -1.
    pub class: i32,
    /// The reference to the export it lies in, from 1, or zero for none.
    pub outer: i32,
    /// The export's name, one of the package's names.
    pub name: &'static str,
    /// The object flags.
    pub flags: u32,
    /// The serialized bytes.
    pub data: Vec<u8>,
}

/// Returns the size of the `.uasset` of a [`package`] with `count` exports, which is the offset of their bytes.
pub fn header_len(count: usize) -> u64 {
    let blank: Vec<Export> = (0..count).map(|_| Export { class: 0, outer: 0, name: "None", flags: 0, data: Vec::new() }).collect();
    package(&blank, count, 522, None).0.len() as u64
}

/// Returns the `.uasset` and the `.uexp` of a package as Unreal 4 cooks it. `count` is the number of exports it states,
/// and `version` the engine's file version, or zero if it states none. Its bulk data starts at `bulk_start`, or after
/// the `.uexp`.
pub fn package(exports: &[Export], count: usize, version: i32, bulk_start: Option<i64>) -> (Vec<u8>, Vec<u8>) {
    package_of(&NAMES, &IMPORTS, exports, count, version, bulk_start)
}

/// Returns a [`package`] with its own name map and imports.
pub fn package_of(names: &[&str], imports: &[Import], exports: &[Export], count: usize, version: i32, bulk_start: Option<i64>) -> (Vec<u8>, Vec<u8>) {
    let mut w = W::default();
    w.u32(0x9e2a_83c1).i32(-7).i32(0).i32(version).i32(0).i32(0);
    let header_at = w.0.len();
    w.i32(0).fstring("None").u32(0x8000_0000);
    let names_at = w.0.len();
    w.i32(names.len() as i32).i32(0).i32(0).i32(0);
    let exports_at = w.0.len();
    w.i32(count as i32).i32(0);
    let imports_at = w.0.len();
    w.i32(imports.len() as i32).i32(0);
    w.zeros(4 + 8 + 4 + 4 + 16).i32(1).zeros(8);
    for _ in 0..2 {
        w.zeros(10).fstring("");
    }
    w.zeros(4).i32(0).zeros(4).i32(0).zeros(4);
    let bulk_at = w.0.len();
    w.zeros(8).zeros(4).i32(0).zeros(8);
    let patch = |w: &mut W, at: usize, v: i32| w.0[at..at + 4].copy_from_slice(&v.to_le_bytes());
    let names_offset = w.0.len() as i32;
    patch(&mut w, names_at + 4, names_offset);
    for n in names {
        w.fstring(n).zeros(4);
    }
    let imports_offset = w.0.len() as i32;
    patch(&mut w, imports_at + 4, imports_offset);
    for import in imports {
        w.zeros(8);
        numbered(&mut w, names, import.class);
        w.i32(import.outer);
        numbered(&mut w, names, import.name);
    }
    let exports_offset = w.0.len() as i32;
    patch(&mut w, exports_at + 4, exports_offset);
    let header = (w.0.len() + 104 * count) as u64;
    let mut uexp = W::default();
    for export in exports {
        w.i32(export.class).zeros(8).i32(export.outer);
        numbered(&mut w, names, export.name);
        w.u32(export.flags).u64(export.data.len() as u64).u64(header + uexp.at()).zeros(4 * 3 + 16 + 4 + 4 * 2 + 4 * 5);
        uexp.0.extend(&export.data);
    }
    uexp.u32(0x9e2a_83c1);
    patch(&mut w, header_at, header as i32);
    let bulk = bulk_start.unwrap_or(header as i64 + uexp.at() as i64);
    w.0[bulk_at..bulk_at + 8].copy_from_slice(&bulk.to_le_bytes());
    (w.0, uexp.0)
}

/// The start of the bulk data that a package with a `fixed` [`Bulk::Ubulk`] must state.
pub const BULK_START: i64 = 1_000;

/// Where the bytes of a texture's mip lie.
pub enum Bulk {
    /// In the export, after the bulk data header.
    Inline(Vec<u8>),
    /// At the end of the export: this many bytes of `0xa7`.
    AtEnd(u32),
    /// In the `.ubulk`.
    Ubulk {
        /// The offset in the file.
        at: i64,
        /// The size in bytes.
        len: u32,
        /// Whether the stored offset is counted from [`BULK_START`].
        fixed: bool,
    },
    /// At the start of the `.uptnl`, this many bytes.
    Optional(u32),
    /// Nowhere.
    Unused,
}

/// Writes the bulk data header of `bulk`, and its bytes if inline. For [`Bulk::AtEnd`], returns where the header's
/// offset lies, which the caller must fill.
pub fn bulk(w: &mut W, bulk: &Bulk) -> Option<usize> {
    let (flags, len, offset): (u32, u32, i64) = match bulk {
        Bulk::Inline(bytes) => (0, bytes.len() as u32, 0),
        Bulk::AtEnd(len) => (0x1 | 0x1_0000, *len, 0),
        Bulk::Ubulk { at, len, fixed: true } => (0x100, *len, at - BULK_START),
        Bulk::Ubulk { at, len, fixed: false } => (0x100 | 0x1_0000, *len, *at),
        Bulk::Optional(len) => (0x800 | 0x1_0000, *len, 0),
        Bulk::Unused => (0x20, 0, 0),
    };
    w.u32(flags).u32(len).u32(len);
    let offset_at = w.0.len();
    w.0.extend(offset.to_le_bytes());
    match bulk {
        Bulk::Inline(bytes) => w.0.extend(bytes),
        Bulk::AtEnd(_) => return Some(offset_at),
        _ => {}
    }
    None
}

/// Writes an object's tagged properties: `SRGB` set to true, and no GUID.
pub fn object(w: &mut W) {
    Tagged(&NAMES).boolean(w, "SRGB", true);
    name(w, "None");
    w.i32(0);
}

/// Writes a texture's pixel format: its name, the offset past its data, the data that `body` writes, and `None`. The
/// offset counts from itself if `departing`. Otherwise it counts from the package's start, for the first export of a
/// package whose `.uasset` has the size `header`.
pub fn formatted(w: &mut W, departing: bool, header: u64, body: impl FnOnce(&mut W)) {
    name(w, "PF_BC7");
    let here = w.0.len();
    w.0.extend(0i64.to_le_bytes());
    body(w);
    let skip = if departing { (w.0.len() - here) as i64 } else { header as i64 + w.0.len() as i64 };
    w.0[here..here + 8].copy_from_slice(&skip.to_le_bytes());
    name(w, "None");
}

/// Returns a `UTexture2D` export's bytes as Unreal 4 cooks it. Each of `levels` is a mip's side in pixels and its
/// bytes. `flag`, which only a modified engine writes, states whether the mips hold bytes; `false` leaves them out. See
/// [`formatted`] for `departing` and `header`.
pub fn texture(departing: bool, flag: Option<bool>, levels: &[(u32, Bulk)], virtual_: bool, header: u64) -> Vec<u8> {
    let mut w = W::default();
    object(&mut w);
    w.zeros(4).i32(1);
    if let Some(flag) = flag {
        w.i32(flag as i32);
    }
    let mut at_end = Vec::new();
    formatted(&mut w, departing, header, |w| {
        w.u32(64).u32(64).u32(0).fstring("PF_BC7").i32(0).i32(levels.len() as i32);
        for (side, level) in levels {
            w.i32(1);
            if flag != Some(false) {
                at_end.extend(bulk(w, level).zip(Some(level)));
            }
            w.u32(*side).u32(*side).u32(1);
        }
        w.i32(virtual_ as i32);
    });
    for (offset_at, level) in at_end {
        let Bulk::AtEnd(len) = level else { continue };
        let at = (header + w.at()) as i64;
        w.0[offset_at..offset_at + 8].copy_from_slice(&at.to_le_bytes());
        w.0.resize(w.0.len() + *len as usize, 0xa7);
    }
    w.0
}
