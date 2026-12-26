// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use urtext_cursor::{Direct, Ranges, Refused};
use urtext_trees::{Hash128, Kind, Trees, Value};
use urtext_unity_fixtures::{object, Kinds, Serialized, OBJECT};

use crate::SerializedFile;

fn hats(format: u32) -> Serialized {
    let kind = |class, hash| Kinds { class, hash: [hash; 16], nodes: OBJECT.to_vec() };
    let objects = vec![(9, 1, object(b"Fedora")), (-4, 0, object(b"Cap"))];
    Serialized { format, kinds: vec![kind(28, 1), kind(114, 2)], objects, externals: vec!["library/hats", "archive:/CAB-1/CAB-1"], ..Serialized::default() }
}

fn read(file: &Serialized, trees: &Trees) -> Result<SerializedFile, Refused> {
    SerializedFile::read(&mut &file.bytes()[..], trees)
}

fn name(file: &SerializedFile, bytes: &[u8], id: i64, trees: &Trees) -> Result<String, Refused> {
    let (held, mut out) = (file.find(id).expect("holds it"), Vec::new());
    Direct(bytes).range(held.at, held.size as usize, &mut out)?;
    let tree = file.tree(held.kind, trees)?;
    let Some(Value::Text(name)) = tree.object(&out)?.get("m_Name") else { panic!("a name") };
    Ok(name.to_string())
}

#[test]
fn a_file_of_each_format_gives_its_objects_their_types_and_the_files_it_refers_to() {
    for format in 17..=22 {
        let (hats, trees) = (hats(format), Trees::default());
        let (bytes, file) = (hats.bytes(), read(&hats, &trees).unwrap_or_else(|why| panic!("{format}: {why}")));
        assert_eq!((file.format(), file.engine()), (format, "2019.4.41f1"));
        assert_eq!(file.objects().iter().map(|held| held.id).collect::<Vec<_>>(), [-4, 9]);
        assert_eq!(file.externals(), ["library/hats", "archive:/CAB-1/CAB-1"]);
        assert_eq!([-1, 0, 1, 2, 3].map(|n| file.external(n)), [None, None, Some("library/hats"), Some("archive:/CAB-1/CAB-1"), None]);
        assert!(file.find(5).is_none());
        assert_eq!(file.kinds(), [Kind::new(28, Hash128([1; 16])), Kind::new(114, Hash128([2; 16])).of_script(Hash128([0x5c; 16]))]);
        assert_eq!(file.objects().iter().map(|held| held.kind).collect::<Vec<_>>(), [0, 1]);
        assert_eq!([-4, 9].map(|id| name(&file, &bytes, id, &trees)), [Ok("Cap".into()), Ok("Fedora".into())]);
    }
}

#[test]
fn an_object_without_a_tree_is_read_by_the_same_tree_of_another_file_and_by_no_other() {
    let (whole, trees) = (hats(21), Trees::default());
    let mut stripped = Serialized { trees: false, ..hats(21) };
    stripped.kinds[1].hash = [3; 16];
    let (bytes, file) = (stripped.bytes(), read(&stripped, &trees).expect("reads"));
    assert_eq!(name(&file, &bytes, -4, &trees), Err(Refused::NoLayoutOf("class 28".into())));
    read(&whole, &trees).expect("reads");
    assert_eq!(name(&file, &bytes, -4, &trees), Ok("Cap".into()));
    assert_eq!(name(&file, &bytes, 9, &trees), Err(Refused::NoLayoutOf("class 114".into())), "its hash is another");
}

#[test]
fn a_tree_without_a_hash_reads_the_objects_of_its_own_file_alone() {
    let (mut hats, trees) = (hats(21), Trees::default());
    hats.kinds[0].hash = [0; 16];
    let (bytes, file) = (hats.bytes(), read(&hats, &trees).expect("reads"));
    assert_eq!((name(&file, &bytes, -4, &trees), trees.len()), (Ok("Cap".into()), 1));
}

#[test]
fn a_file_is_read_by_its_own_trees_and_leaves_none_if_it_is_refused() {
    let (good, trees) = (hats(21), Trees::default());
    let mut other = hats(21);
    other.kinds.iter_mut().for_each(|kind| kind.nodes.truncate(1));
    let refused = Serialized { objects: vec![(1, 9, vec![])], ..other.clone() };
    assert!(read(&refused, &trees).is_err() && trees.is_empty());
    read(&other, &trees).expect("reads");
    let file = read(&good, &trees).expect("reads");
    assert_eq!(name(&file, &good.bytes(), 9, &trees), Ok("Fedora".into()));
}

#[test]
fn a_file_of_another_kind_or_version_is_refused() {
    let refused = |change: &dyn Fn(&mut Vec<u8>)| {
        let mut bytes = hats(21).bytes();
        change(&mut bytes);
        SerializedFile::read(&mut &bytes[..], &Trees::default()).err()
    };
    assert_eq!(refused(&|bytes| bytes[11] = 23), Some(Refused::Version(23)));
    assert_eq!(refused(&|bytes| bytes[11] = 16), Some(Refused::Version(16)));
    assert_eq!(refused(&|bytes| bytes[8] = 9), Some(Refused::Magic));
    assert_eq!(refused(&|bytes| bytes[..12].copy_from_slice(b"UnityFS\0\0\0\0\x07")), Some(Refused::Magic), "a bundle");
    assert!(matches!(refused(&|bytes| bytes[16] = 1), Some(Refused::Unsupported(_))), "its numbers are big-endian");
    assert_eq!(refused(&|bytes| _ = bytes.pop()), Some(Refused::Short));
    assert_eq!(refused(&|bytes| bytes.clear()), Some(Refused::Short));
}

#[test]
fn objects_that_share_a_number_or_bytes_or_have_no_type_are_refused() {
    let refused = |objects: Vec<(i64, u32, Vec<u8>)>| read(&Serialized { objects, ..hats(21) }, &Trees::default()).err();
    assert_eq!(refused(vec![(1, 0, vec![1]), (1, 0, vec![2])]), Some(Refused::Malformed("the number of an object")));
    assert_eq!(refused(vec![(1, 2, vec![1])]), Some(Refused::Malformed("the type of an object")));
    let file = Serialized { objects: vec![(1, 0, vec![1; 8]), (2, 0, vec![2; 8])], ..hats(21) };
    let mut bytes = file.bytes();
    let entry = [&2i64.to_le_bytes()[..], &8u32.to_le_bytes(), &8u32.to_le_bytes()].concat();
    let at = bytes.windows(entry.len()).position(|held| held == entry).expect("the second object");
    bytes[at + 8..at + 16].copy_from_slice(&[0, 0, 0, 0, 9, 0, 0, 0]);
    assert_eq!(SerializedFile::read(&mut &bytes[..], &Trees::default()).err(), Some(Refused::Malformed("the size of the objects")));
    bytes[at + 8] = 200;
    assert_eq!(SerializedFile::read(&mut &bytes[..], &Trees::default()).err(), Some(Refused::Short));
}
