// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::sync::Arc;

use urtext_cursor::{Cursor, Refused};
use urtext_unity_fixtures::{object, tree, Node, OBJECT};

use crate::{Hash128, Kind, Tree, Trees};

const KIND: Kind = Kind { class: 114, script: Some(Hash128([1; 16])), hash: Hash128([7; 16]) };

// Trees that hold the one that `nodes` make as a file of the game does.
fn kept(nodes: &[Node]) -> Trees {
    let (trees, bytes) = (Trees::default(), tree(21, nodes));
    let read = trees.read(&KIND, &mut Cursor::new(&bytes), 21).expect("reads");
    trees.keep(KIND, &read);
    trees
}

fn supplied(text: &str) -> Trees {
    let trees = Trees::default();
    trees.supply(text).expect("is a layout");
    trees
}

fn held(trees: &Trees) -> Arc<Tree> {
    trees.get(&KIND).expect("is held")
}

#[test]
fn a_layout_reads_as_the_tree_it_was_written_from() {
    let trees = kept(&OBJECT);
    let text = trees.layout(&KIND).expect("can be stated");
    assert!(text.starts_with(&format!("{KIND} Hat\n  m_Name: string\n    Array: Array, aligned\n      size: int\n")), "{text}");
    let again = supplied(&format!("\u{feff}# Worn.\n\n{}", text.replacen('\n', "\r\n  # Its fields.\r\n\r\n", 1)));
    assert_eq!(again.supply(&text).map(|supplied| supplied[0].matches_hash), Ok(None));
    assert_eq!((again.layout(&KIND), again.is_empty(), again.bytes()), (Some(text), true, Trees::default().bytes()));
    let bytes = object(b"Fedora");
    assert_eq!(held(&again).object(&bytes).map(|hat| hat.fields().count()), held(&trees).object(&bytes).map(|hat| hat.fields().count()));
}

#[test]
fn a_tree_that_the_text_cannot_state_has_no_layout() {
    let hat = |kind, name, of, field| kept(&[Node::new(0, kind, name, 4), Node::new(1, of, field, 4)]).layout(&KIND);
    assert!(hat("Hat", "Base", "int", "tilt").is_some());
    for (kind, name) in [("Hat", "Cap"), ("Hat, aligned", "Base"), ("", "Base"), (" Hat", "Base")] {
        assert_eq!(hat(kind, name, "int", "tilt"), None, "{kind} {name}");
    }
    for (of, field) in [("int", "#tilt"), ("int", "  tilt"), ("int", ""), ("int", "a: b"), ("int\r", "tilt"), ("int, aligned", "tilt"), ("", "tilt"), ("int", "a\nb"), ("Array", "tilt")] {
        assert_eq!(hat("Hat", "Base", of, field), None, "{of} {field}");
    }
}

#[test]
fn a_tree_that_repeats_a_long_name_has_no_layout() {
    let long = "x".repeat(4000).leak();
    let nodes = |count| [&[Node::new(0, "Hat", "Base", -1)][..], &vec![Node::new(1, "int", long, 4); count]].concat();
    // One long name is written once for each node here, so the text would be hundreds of times the tree.
    assert_eq!(kept(&nodes(300)).layout(&KIND), None);
    assert!(kept(&[&OBJECT[..], &nodes(1)[1..]].concat()).layout(&KIND).is_some());
}

// Two classes that no game changed, with the hashes the engine gave them.
const FILTER: &str = "33 9d1630b1d7e3bc24abe46e5860a2a179 MeshFilter
  m_GameObject: PPtr<GameObject>
    m_FileID: int
    m_PathID: SInt64
  m_Mesh: PPtr<Mesh>
    m_FileID: int
    m_PathID: SInt64
";

const TEXT: &str = "49 486ba4e15dbd6aea8ac1a064305889c8 TextAsset
  m_Name: string
    Array: Array, aligned
      size: int
      data: char
  m_Script: string
    Array: Array, aligned
      size: int
      data: char
";

#[test]
fn a_layout_has_the_engines_hash_only_if_it_states_the_same_fields() {
    let layout = |text: &str| Trees::default().supply(text).expect("is a layout")[0];
    assert_eq!([FILTER, TEXT].map(|text| layout(text).matches_hash), [Some(true); 2]);
    for (from, to) in [("m_Mesh", "m_Hat"), ("PPtr<Mesh>", "PPtr<Mesh>, aligned"), ("MeshFilter", "MeshFilter, version 2"), ("m_PathID: SInt64", "m_PathID: UInt64")] {
        let text = FILTER.replace(from, to);
        assert_eq!(layout(&text).matches_hash, Some(false), "{to}");
        assert_eq!(supplied(&text).layout(&layout(&text).kind), Some(text), "{to}");
    }
}

#[test]
fn the_hash_does_not_tell_which_field_lies_in_which() {
    let flat = "33 9d1630b1d7e3bc24abe46e5860a2a179 MeshFilter, size 24
  m_GameObject: PPtr<GameObject>, size 12
  m_FileID: int
  m_PathID: SInt64
  m_Mesh: PPtr<Mesh>, size 12
  m_FileID: int
  m_PathID: SInt64
";
    let trees = Trees::default();
    let layout = trees.supply(flat).expect("is a layout")[0];
    assert_eq!(layout.matches_hash, Some(true));
    assert_eq!(trees.get(&layout.kind).map(|tree| tree.object(&[0; 24]).is_err()), Some(true));
    assert_ne!(trees.look_up(&layout.kind).1, supplied(FILTER).look_up(&layout.kind).1);
}

#[test]
fn a_tree_of_the_games_files_comes_before_one_supplied() {
    let cap = format!("{KIND} Cap\n  worn: bool\n");
    let trees = supplied(&cap);
    assert_eq!(held(&trees).class(), "Cap");
    trees.keep(KIND, &held(&kept(&OBJECT)));
    assert_eq!(held(&trees).class(), "Hat");
    trees.supply(&cap).expect("is a layout");
    assert_eq!(held(&trees).class(), "Hat");
}

#[test]
fn a_text_that_is_no_layout_is_refused_by_the_line_at_fault() {
    let refused = |text: &str| {
        let trees = Trees::default();
        let why = trees.supply(text).expect_err("is refused");
        assert!(trees.get(&Kind::new(33, Hash128(0x9d1630b1d7e3bc24abe46e5860a2a179u128.to_be_bytes()))).is_none(), "adds none");
        (why.line, why.why)
    };
    let hash = "9d1630b1d7e3bc24abe46e5860a2a178";
    let heads = ["33", "33 9d1630 Hat", "33 00000000000000000000000000000000 Hat", "33 +d1630b1d7e3bc24abe46e5860a2a179 Hat", &format!("Hat {hash} Hat"), &format!("+33 {hash} Hat"), &format!("114 {hash} script Hat")];
    for text in heads {
        assert_eq!(refused(&format!("{FILTER}{text}\n")), (8, Refused::Malformed("the first line of a layout")), "{text}");
    }
    let fields = ["m_Hat", "m_Hat: ", ": int", "m_Hat : int", "m_Hat: int ", "m_Hat: int, padded", "m_Hat: int, size x", "m_Hat: int, size -2", "m_Hat: int, version 70000", "m_Hat: int, size +4", "m_Hat: int, version 02", "m_Hat: int, size 4, size 8", "m_Hat: int, aligned, aligned"];
    for text in fields {
        assert_eq!(refused(&format!("{FILTER}  {text}\n  m_Cap: int\n")), (8, Refused::Malformed("a field")), "{text}");
    }
    for indent in [" ", "   ", "\t", "        ", " \t"] {
        assert_eq!(refused(&format!("{FILTER}{indent}m_Hat: int\n")), (8, Refused::Malformed("the indentation of a field")), "{indent:?}");
        assert_eq!(refused(&format!("33 {hash} Hat\n{indent}m_Hat: int\n")), (2, Refused::Malformed("the indentation of a field")), "{indent:?}");
    }
    assert_eq!(refused(&format!("# Hats.\n{FILTER}  m_Hat: Hat\n  m_Cap: int\n")), (9, Refused::Malformed("a type without fields or a size")));
    assert_eq!(refused(&format!("{FILTER}  m_Hats: Array\n    data: int\n  m_Cap: int\n")).0, 8);
    assert_eq!(refused(&format!("{FILTER}{FILTER}")), (8, Refused::Malformed("a second layout of one kind")));
}
