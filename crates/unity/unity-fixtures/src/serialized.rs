// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::{object, tree, Node, OBJECT};

/// A serialized file.
#[derive(Clone, Debug)]
pub struct Serialized {
    /// The version of its format, 17 to 22.
    pub format: u32,
    /// The version of the engine that wrote it.
    pub engine: &'static str,
    /// Whether it holds its types' trees.
    pub trees: bool,
    /// The types of its objects.
    pub kinds: Vec<Typed>,
    /// Its objects: the number, the index of the type and the bytes of each.
    pub objects: Vec<(i64, u32, Vec<u8>)>,
    /// The files it refers to.
    pub externals: Vec<&'static str>,
}

/// What some objects are.
#[derive(Clone, Debug)]
pub struct Typed {
    /// The number of their class.
    pub class: i32,
    /// The hash of their type tree.
    pub hash: [u8; 16],
    /// Their type tree.
    pub nodes: Vec<Node>,
}

impl Default for Serialized {
    fn default() -> Self {
        Serialized { format: 21, engine: "2019.4.41f1", trees: true, kinds: Vec::new(), objects: Vec::new(), externals: Vec::new() }
    }
}

impl Serialized {
    /// Returns a file of version `format` with two objects stored by [`OBJECT`]: number 9 of a script, named `Fedora`, and
    /// number -4 of class 28, named `Cap`.
    pub fn hats(format: u32) -> Serialized {
        let kind = |class, hash| Typed { class, hash: [hash; 16], nodes: OBJECT.to_vec() };
        Serialized {
            format,
            kinds: vec![kind(28, 1), kind(114, 2)],
            objects: vec![(9, 1, object(b"Fedora")), (-4, 0, object(b"Cap"))],
            externals: vec!["library/hats", "archive:/CAB-1/CAB-1"],
            ..Serialized::default()
        }
    }

    /// Returns the file's bytes.
    pub fn bytes(&self) -> Vec<u8> {
        let large = self.format >= 22;
        let head = if large { 48 } else { 20 };
        let (mut held, mut places) = (Vec::new(), Vec::new());
        for (_, _, bytes) in &self.objects {
            held.resize(held.len().next_multiple_of(8), 0);
            places.push(held.len());
            held.extend(bytes);
        }
        let metadata = self.metadata(head, &places);
        let data = (head + metadata.len()).next_multiple_of(16);
        let len = data + held.len();
        let mut file = Vec::new();
        let sizes = if large { [0; 3] } else { [metadata.len(), len, data] }.map(|size| (size as u32).to_be_bytes());
        for word in [sizes[0], sizes[1], self.format.to_be_bytes(), sizes[2], [0; 4]] {
            file.extend(word);
        }
        if large {
            file.extend((metadata.len() as u32).to_be_bytes());
            file.extend([len as u64, data as u64, 0].map(u64::to_be_bytes).concat());
        }
        file.extend(metadata);
        file.resize(data, 0);
        file.extend(held);
        file
    }

    fn metadata(&self, head: usize, places: &[usize]) -> Vec<u8> {
        let mut out = [self.engine.as_bytes(), &[0], &19u32.to_le_bytes(), &[self.trees.into()]].concat();
        out.extend((self.kinds.len() as u32).to_le_bytes());
        for kind in &self.kinds {
            out.extend(kind.class.to_le_bytes());
            out.extend([0, 0xff, 0xff]);
            if kind.class == 114 {
                out.extend([0x5c; 16]);
            }
            out.extend(kind.hash);
            if self.trees {
                out.extend(tree(self.format, &kind.nodes));
                if self.format >= 21 {
                    out.extend([1u32, 0].map(u32::to_le_bytes).concat());
                }
            }
        }
        let align = |out: &mut Vec<u8>| out.resize((head + out.len()).next_multiple_of(4) - head, 0);
        out.extend((self.objects.len() as u32).to_le_bytes());
        for ((id, kind, bytes), &place) in self.objects.iter().zip(places) {
            align(&mut out);
            out.extend(id.to_le_bytes());
            if self.format >= 22 { out.extend((place as u64).to_le_bytes()) } else { out.extend((place as u32).to_le_bytes()) }
            out.extend([bytes.len() as u32, *kind].map(u32::to_le_bytes).concat());
        }
        out.extend(1u32.to_le_bytes());
        out.extend(1u32.to_le_bytes());
        align(&mut out);
        out.extend(5i64.to_le_bytes());
        out.extend((self.externals.len() as u32).to_le_bytes());
        for external in &self.externals {
            out.extend([0; 1 + 16 + 4]);
            out.extend(external.bytes().chain([0]));
        }
        if self.format >= 20 {
            out.extend([0; 4]);
        }
        out.push(0);
        out
    }
}
