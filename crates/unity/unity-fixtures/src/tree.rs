// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

/// A node of a type tree.
#[derive(Clone, Copy, Debug)]
pub struct Node {
    /// How many nodes it lies in.
    pub level: u8,
    /// Its type.
    pub kind: &'static str,
    /// Its field's name.
    pub name: &'static str,
    /// The size of its value, or -1 if values differ in size.
    pub size: i32,
    /// Whether it is an array: a count and elements.
    pub array: bool,
    /// Whether padding follows its value.
    pub aligned: bool,
}

// Some of the names every engine holds, by their offsets.
const BUILT_IN: [(u32, &str); 5] = [(49, "Array"), (222, "int"), (427, "m_Name"), (840, "string"), (1152, "FileSize")];

impl Node {
    /// Returns a node that is neither an array nor padded.
    pub const fn new(level: u8, kind: &'static str, name: &'static str, size: i32) -> Node {
        Node { level, kind, name, size, array: false, aligned: false }
    }

    /// Returns the node as an array.
    pub const fn array(self) -> Node {
        Node { array: true, ..self }
    }

    /// Returns the node with padding after its value.
    pub const fn aligned(self) -> Node {
        Node { aligned: true, ..self }
    }
}

/// Returns a type tree as a serialized file of version `format` holds it.
pub fn tree(format: u32, nodes: &[Node]) -> Vec<u8> {
    let (mut held, mut names) = (Vec::new(), Vec::new());
    let mut named = |name: &str| match BUILT_IN.iter().find(|known| known.1 == name) {
        Some((offset, _)) => offset | 1 << 31,
        None => {
            let at = names.len() as u32;
            names.extend(name.bytes().chain([0]));
            at
        }
    };
    for (n, node) in nodes.iter().enumerate() {
        held.extend([1, 0, node.level, node.array.into()]);
        held.extend([named(node.kind), named(node.name), node.size as u32, n as u32, if node.aligned { 0x4000 } else { 0 }].map(u32::to_le_bytes).concat());
        if format >= 19 {
            held.extend([0; 8]);
        }
    }
    [&(nodes.len() as u32).to_le_bytes()[..], &(names.len() as u32).to_le_bytes(), &held, &names].concat()
}
