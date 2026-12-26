// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use urtext_unreal_fixtures::{Packing, Typed, Usmap};

use crate::{Mappings, Refused, Shape};

const INT: Typed = Typed::Plain(2);
const BYTE: Typed = Typed::Plain(0);

fn hats() -> Usmap {
    Usmap {
        enums: vec![("EBrim", vec![(0, "Narrow"), (1, "Wide")]), ("ebrim", vec![(0, "Other")])],
        structs: vec![
            ("Hat", Some("Clothing"), 7, vec![(5, 1, "Felt", Typed::Struct("Cloth")), (0, 4, "Layers", INT), (4, 1, "Brim", Typed::Enum(&BYTE, "EBrim"))]),
            ("Clothing", None, 1, vec![(0, 1, "Price", Typed::Map(&INT, &Typed::Array(&Typed::Set(&Typed::Optional(&BYTE)))))]),
            ("Cloth", None, 0, vec![]),
            ("Loop", Some("LOOP"), 0, vec![]),
        ],
        ..Usmap::default()
    }
}

#[test]
fn a_property_is_told_by_its_number_among_its_classs_own_then_its_parents_in_every_version_of_the_file() {
    for format in 0..=5 {
        let mappings = Mappings::read(&Usmap { format, ..hats() }.bytes()).expect("reads");
        let hat = mappings.schema("hAT").expect("a hat");
        let field = |slot| hat.field(slot).map(|field| (field.name, field.index));
        assert_eq!([0, 3, 4, 5, 6, 7, 8].map(field), [Some(("Layers", 0)), Some(("Layers", 3)), Some(("Brim", 0)), Some(("Felt", 0)), None, Some(("Price", 0)), None], "{format}");
        assert!(matches!(hat.field(4).unwrap().kind.shape(), Shape::Enum(under, "EBrim") if matches!(under.shape(), Shape::Plain("ByteProperty"))));
        assert_eq!(format!("{:?}", hat.field(7).unwrap().kind), "Map(Plain(\"IntProperty\"), Array(Set(Optional(Plain(\"ByteProperty\")))))");
        assert_eq!((hat.field(5).unwrap().kind.schema().unwrap().name(), hat.parent().unwrap().name(), mappings.len()), ("Cloth", "Clothing", 4));
        assert_eq!([0, 1, 2].map(|value| mappings.enumerated("EBrim", value)), [Some("Narrow"), Some("Wide"), None], "{format}");
        assert!(mappings.schema("Loop").unwrap().field(9).is_none() && mappings.schema("Scarf").is_none());
    }
    let sparse = Usmap { enums: vec![("EBrim", vec![(1 << 40, "Wide"), (-1, "None"), (-1, "Never")])], ..Usmap::default() };
    let sparse = Mappings::read(&sparse.bytes()).expect("reads");
    assert_eq!([-1, 1 << 40, 0].map(|value| sparse.enumerated("EBrim", value)), [Some("None"), Some("Wide"), None]);
}

#[test]
fn a_packed_file_reads_as_the_whole_one_and_states_the_engine_it_was_made_at() {
    let read = |packing, stated| Mappings::read(&Usmap { packing, stated, ..hats() }.bytes()).map(|read| (read.len(), read.version()));
    assert_eq!([None, Some(Packing::Oodle), Some(Packing::Zstd)].map(|packing| read(packing, None)), [(4, None); 3].map(Ok));
    assert_eq!([(522, 0), (522, 1009), (0, 0)].map(|stated| read(None, Some(stated))), [Some(522), Some(1009), None].map(|version| Ok((4, version))));
    assert_eq!(read(Some(Packing::Zlib), None), Err(Refused::Compression("codec 9".into())));
}

#[test]
fn a_file_cut_anywhere_of_another_kind_or_with_types_too_deep_is_refused() {
    let bytes = hats().bytes();
    for len in 0..bytes.len() {
        assert!(Mappings::read(&bytes[..len]).is_err(), "at {len}");
    }
    let vast = [&[0xc4, 0x30, 5][..], &[0; 5], &[0, 0, 0, 0], &((8u32 << 20) + 1).to_le_bytes()].concat();
    assert_eq!(Mappings::read(&vast).err(), Some(Refused::Malformed("a mappings file's size")));
    assert_eq!(Mappings::read(&[0; 40]).err(), Some(Refused::Magic));
    assert_eq!(Mappings::read(&[0xc4, 0x30, 6, 0]).err(), Some(Refused::Version(6)));
    let deep = (0..40).fold(INT, |typed, _| Typed::Array(Box::leak(Box::new(typed))));
    let deep = Usmap { structs: vec![("Hat", None, 1, vec![(0, 1, "Layers", deep)])], ..Usmap::default() };
    assert_eq!(Mappings::read(&deep.bytes()).err(), Some(Refused::Malformed("a type")));
}
