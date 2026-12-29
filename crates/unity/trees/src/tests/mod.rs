// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

mod layouts;

use std::sync::Arc;

use urtext_cursor::{Cursor, Refused};
use urtext_unity_fixtures::{object, tree, Node, OBJECT};

use crate::{Hash128, Kind, Reference, Tree, Trees, Value};

const KIND: Kind = Kind { class: 114, script: Some(Hash128([1; 16])), hash: Hash128([7; 16]) };

fn read(nodes: &[Node]) -> Result<Arc<Tree>, Refused> {
    let bytes = tree(21, nodes);
    let mut c = Cursor::new(&bytes);
    let read = Trees::default().read(&KIND, &mut c, 21)?;
    assert_eq!(c.left(), 0);
    Ok(read)
}

fn shown(value: Value) -> String {
    match value {
        Value::Struct(held) => format!("{} {{{}}}", held.type_name(), held.fields().map(|(name, value)| format!("{name}: {}", shown(value))).collect::<Vec<_>>().join(", ")),
        Value::Array(held) => format!("{} [{}]", held.type_name(), held.iter().map(shown).collect::<Vec<_>>().join(", ")),
        value => format!("{value:?}"),
    }
}

#[test]
fn every_field_is_read_by_its_type_and_found_by_its_name() {
    let (hat, bytes) = (read(&OBJECT).expect("reads"), object(b"Fedora"));
    let held = hat.object(&bytes).expect("reads");
    assert_eq!((hat.class(), held.type_name()), ("Hat", "Hat"));
    let fields: Vec<_> = held.fields().map(|(name, value)| (name, shown(value))).collect();
    let under = Reference { file: 1, id: -77 };
    assert_eq!(fields, [
        ("m_Name", r#"Text("Fedora")"#.to_string()),
        ("worn", "Bool(true)".into()),
        ("tilt", "Int(-3)".into()),
        ("brim", "Unsigned(40000)".into()),
        ("made", "Int(-5)".into()),
        ("weight", format!("Unsigned({})", u64::MAX - 1)),
        ("height", "Float(1.5)".into()),
        ("width", "Double(-0.25)".into()),
        ("under", "Object(None)".into()),
        ("over", format!("Object(Some({under:?}))")),
        ("tip", "Vector2f {x: Float(2.0), y: Float(-4.0)}".into()),
        ("stripes", "short [Int(7), Int(-8), Int(9)]".into()),
        ("flags", "bool [Bool(true), Bool(false)]".into()),
        ("pins", r#"pair [pair {first: Text("pearl"), second: Unsigned(6)}, pair {first: Text(""), second: Unsigned(7)}]"#.into()),
        ("felt", "Bytes([9, 8, 7, 6, 5])".into()),
        ("thread", r#"Unread("Thread")"#.into()),
        ("empty", "Empty {}".into()),
        ("box", "Box {lids: Empty [Empty {}, Empty {}, Empty {}, Empty {}]}".into()),
        ("last", "Int(-1)".into()),
    ]);
    for (name, value) in fields {
        assert_eq!(held.get(name).map(shown), Some(value));
    }
    assert!(held.get("lost").is_none());
}

#[test]
fn a_struct_states_the_version_of_its_type() {
    for (format, size) in [(17, 24), (21, 32)] {
        let mut bytes = tree(format, &OBJECT);
        bytes[8..].chunks_exact_mut(size).take(OBJECT.len()).enumerate().for_each(|(n, node)| node[0] = n as u8);
        let hat = Trees::default().read(&KIND, &mut Cursor::new(&bytes), format).expect("reads");
        let object = object(b"Fedora");
        let Some(Value::Struct(tip)) = hat.object(&object).expect("reads").get("tip") else { panic!("tip is no struct") };
        assert_eq!(OBJECT[usize::from(tip.version())].name, "tip", "{format}");
    }
}

#[test]
fn a_string_that_is_not_text_is_given_as_bytes() {
    let (hat, bytes) = (read(&OBJECT).expect("reads"), object(&[0xff, 0xfe, 1]));
    let held = hat.object(&bytes).expect("reads");
    assert!(matches!(held.get("m_Name"), Some(Value::Bytes([0xff, 0xfe, 1]))));
}

#[test]
fn an_array_of_elements_of_one_size_gives_their_bytes() {
    let (hat, bytes) = (read(&OBJECT).expect("reads"), object(b"Cap"));
    let held = hat.object(&bytes).expect("reads");
    let packed = |name| match held.get(name) {
        Some(Value::Array(held)) => (held.len(), held.packed()),
        other => panic!("{other:?}"),
    };
    assert_eq!(packed("stripes"), (3, Some(&[7, 0, 0xf8, 0xff, 9, 0][..])));
    assert_eq!(packed("flags"), (2, None), "padding follows each");
    assert_eq!(packed("pins"), (2, None));
}

#[test]
fn an_object_that_is_not_as_long_as_its_tree_says_is_refused() {
    let (hat, bytes) = (read(&OBJECT).expect("reads"), object(b"Bowler"));
    for len in 0..bytes.len() {
        assert!(hat.object(&bytes[..len]).is_err(), "{len}");
    }
    assert_eq!(hat.object(&[&bytes[..], &[0]].concat()).err(), Some(Refused::Malformed("an object's length")));
}

#[test]
fn empty_values_cannot_take_longer_to_pass_than_the_object_is_long() {
    let of_nothing = [Node::new(0, "Hat", "Base", -1), Node::new(1, "vector", "lids", -1), Node::new(2, "Array", "Array", -1).array(), Node::new(3, "int", "size", 4), Node::new(3, "Empty", "data", 0)];
    let hat = read(&of_nothing).expect("reads");
    let many = Some(Refused::Malformed("the number of empty values"));
    assert!(hat.object(&100u32.to_le_bytes()).is_ok());
    assert_eq!(hat.object(&u32::MAX.to_le_bytes()).err(), many);
    let mut with_a_byte = of_nothing.to_vec();
    with_a_byte[4] = Node::new(3, "Lid", "data", -1);
    with_a_byte.push(Node::new(4, "int", "size", 4));
    with_a_byte.resize(200, Node::new(4, "Empty", "none", 0).aligned());
    let (hat, object) = (read(&with_a_byte).expect("reads"), |count: u32| [&count.to_le_bytes()[..], &vec![0; 4 * count as usize]].concat());
    assert!(hat.object(&object(5)).is_ok());
    assert_eq!(hat.object(&object(5_000)).err(), many);
    // A struct of one size is passed over at once only if none of its fields is empty.
    with_a_byte.iter_mut().skip(5).for_each(|node| node.aligned = false);
    assert_eq!(read(&with_a_byte).expect("reads").object(&object(5_000)).err(), many);
    // A file can hold many objects of a few bytes, each stored by one long tree.
    let long: Vec<_> = [of_nothing[0]].into_iter().chain((0..2_000).map(|_| Node::new(1, "Empty", "none", 0))).collect();
    assert_eq!(read(&long).expect("reads").object(&[]).err(), many);
}

#[test]
fn an_object_with_managed_references_is_refused_as_not_supported() {
    for managed in [Node::new(1, "ReferencedObjectData", "data", 0), Node::new(1, "ManagedReferencesRegistry", "references", -1), Node::new(1, "Later", "data", -1)] {
        let hat = read(&[Node::new(0, "Hat", "Base", -1), managed]).expect("reads");
        assert!(matches!(hat.object(&[]), Err(Refused::Unsupported(_))), "{managed:?}");
    }
}

#[test]
fn a_tree_that_no_engine_writes_is_refused() {
    let (base, array) = (Node::new(0, "Hat", "Base", -1), Node::new(1, "Array", "Array", -1).array());
    let count = Node::new(2, "int", "size", 4);
    let level = Refused::Malformed("the level of a type tree's node");
    assert_eq!(read(&[]).err(), Some(Refused::Malformed("a type tree without a node")));
    assert_eq!(read(&[base, count]).err(), Some(level.clone()), "a level is left out");
    assert_eq!(read(&[base, base]).err(), Some(level), "two roots");
    assert_eq!(read(&[base, array, count]).err(), Some(Refused::Malformed("an array in a type tree")));
    assert_eq!(read(&[base, array, count, count, count]).err(), Some(Refused::Malformed("an array in a type tree")));
    assert_eq!(read(&[base, array, count.aligned(), count]).err(), Some(Refused::Malformed("an array's count in a type tree")));
    let named = |word: u32| {
        let mut bytes = tree(21, &[base]);
        bytes[12..16].copy_from_slice(&word.to_le_bytes());
        Trees::default().read(&KIND, &mut Cursor::new(&bytes), 21).err()
    };
    assert!(matches!(named(1 << 31 | 3), Some(Refused::Unsupported(_))), "no built-in name starts there");
    assert_eq!(named(900), Some(Refused::Malformed("a name in a type tree")));
}

#[test]
fn the_first_tree_of_a_kind_is_kept_and_found_by_that_kind_alone() {
    let (trees, kept) = (Trees::default(), read(&OBJECT).expect("reads"));
    trees.keep(KIND, &kept);
    trees.keep(KIND, &read(&OBJECT[..1]).expect("reads"));
    assert!(trees.get(&KIND).is_some_and(|found| Arc::ptr_eq(&found, &kept)));
    for other in [Kind { class: 28, ..KIND }, Kind { script: None, ..KIND }, Kind { hash: Hash128([8; 16]), ..KIND }] {
        assert!(trees.get(&other).is_none(), "{other:?}");
    }
}

#[test]
fn files_that_hold_the_same_tree_share_one() {
    let (trees, kept) = (Trees::default(), read(&OBJECT).expect("reads"));
    trees.keep(KIND, &kept);
    let again = trees.read(&KIND, &mut Cursor::new(&tree(21, &OBJECT)), 21).expect("reads");
    assert!(Arc::ptr_eq(&again, &kept));
}

#[test]
fn a_string_is_read_from_the_first_bytes_of_an_object() {
    let (hat, bytes) = (read(&OBJECT).expect("reads"), object(b"Fedora"));
    assert_eq!(hat.name_in(&bytes[..10]), Ok(Some("Fedora")));
    assert_eq!(hat.name_in(&bytes[..9]), Err(Refused::Short));
    assert_eq!(hat.name_in(&object(&[0xff])), Ok(None));
    let nameless = read(&[Node::new(0, "Hat", "Base", -1), Node::new(1, "int", "m_Name", 4)]).expect("reads");
    assert_eq!((hat.is_named(), nameless.is_named(), nameless.name_in(&[])), (true, false, Ok(None)));
    let late = read(&[Node::new(0, "Hat", "Base", -1), Node::new(1, "int", "size", 4), Node::new(1, "string", "m_Name", -1), OBJECT[2], OBJECT[3], OBJECT[4]]).expect("reads");
    assert_eq!(late.name_in(&[&[9, 0, 0, 0, 3, 0, 0, 0][..], b"Cap"].concat()), Ok(Some("Cap")));
}

#[test]
fn saved_trees_read_the_same_objects() {
    let (trees, plain) = (Trees::default(), Kind { script: None, ..KIND });
    trees.keep(KIND, &read(&OBJECT).expect("reads"));
    let bytes = tree(18, &OBJECT[..5]);
    trees.keep(plain, &trees.read(&plain, &mut Cursor::new(&bytes), 18).expect("reads"));
    let saved = trees.bytes();
    let back = Trees::saved(&saved).expect("reads");
    assert_eq!((back.len(), back.bytes() == saved), (2, true));
    let fedora = object(b"Fedora");
    let shown_by = |trees: &Trees| shown(Value::Struct(trees.get(&KIND).expect("is kept").object(&fedora).expect("reads")));
    assert_eq!(shown_by(&back), shown_by(&trees));
    assert_eq!(Trees::saved(&saved[..saved.len() - 1]).err(), Some(Refused::Malformed("what was saved")));
    assert_eq!(Trees::saved(b"").err(), Some(Refused::Magic));
}
