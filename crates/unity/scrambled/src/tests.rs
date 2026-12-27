// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::sync::Mutex;

use read_at::ReadAt;
use urtext_archive::{Contents, Unpacker};
use urtext_blocks::Codec;
use urtext_cursor::{Ranges, Refused};
use urtext_unity_fixtures::{patterned, scrambled, tables, Archive, Packing};

use crate::{list, NotTables, ScrambleTables};

fn held() -> ScrambleTables {
    ScrambleTables::new(&tables()).expect("are tables")
}

fn archives(source: &dyn ReadAt, tables: Option<&ScrambleTables>) -> Result<Vec<urtext_archive::Archive>, Refused> {
    let mut all = Vec::new();
    list::archives(source, tables, &mut Unpacker::default(), &mut |archive, _| {
        all.push(archive);
        Ok(())
    })?;
    Ok(all)
}

fn made(packing: Packing) -> Archive {
    Archive::hats(Some(packing), &patterned(900, 3))
}

#[test]
fn every_file_of_the_archives_in_a_file_reads_back() {
    // Its blocks are of every length that is scrambled in another way: under 36 bytes, under 128, and over.
    let small = Archive { files: vec![("a.bin", vec![5; 9]), ("b.bin", vec![6; 150])], block: 9, ..made(Packing::Lz4) };
    let all = [made(Packing::Oodle), made(Packing::Lz4), small];
    let bytes = [scrambled(&all[0]), vec![0; 5000], scrambled(&all[1]), scrambled(&all[2]), vec![0; 3]].concat();
    let (source, mut out) = (&bytes[..], Vec::new());
    let archives = archives(&source, Some(&held())).expect("reads");
    assert_eq!(archives.len(), 3);
    let places: Vec<_> = archives.iter().map(|archive| archive.place()).collect();
    assert_eq!((places[0].start, places[1].start - places[0].end, places[2].start - places[1].end, places[2].end), (0, 5000, 0, bytes.len() as u64 - 3));
    let again = list::archive(&source, places[1].start, Some(&held()), &mut Unpacker::default()).expect("reads");
    assert_eq!((again.place(), again.entries().len()), (places[1].clone(), all[1].files.len()));
    assert_eq!(list::archive(&source, u64::MAX, Some(&held()), &mut Unpacker::default()).err(), Some(Refused::Short));
    let mut unpacker = Unpacker::default();
    for (archive, made) in archives.iter().zip(&all) {
        assert_eq!(archive.entries().map(|entry| (entry.path(), entry.is_serialized())).collect::<Vec<_>>(), made.files.iter().map(|file| (file.0, !file.0.contains('.'))).collect::<Vec<_>>());
        let mut contents = Contents::new(archive, &source, &mut unpacker);
        for (path, want) in &made.files {
            let mut member = contents.member(archive.find(path).expect("holds it"));
            // The second part leaves a block behind, which the next archive must not be read from.
            for part in [0..want.len(), 1..5] {
                member.range(part.start as u64, part.len(), &mut out).expect("reads");
                assert!(out == want[part], "{path}");
            }
        }
    }
}

#[test]
fn tables_are_read_from_digits_however_they_are_broken_into_lines() {
    let digits: Vec<String> = tables().chunks(50).map(|line| line.iter().map(|byte| format!("{byte:02X}")).collect()).collect();
    let read: ScrambleTables = digits.join("\r\n ").parse().expect("reads");
    let bytes = scrambled(&made(Packing::Lz4));
    assert_eq!(archives(&&bytes[..], Some(&read)).expect("reads").len(), 1);
    assert_eq!(digits[1..].concat().parse::<ScrambleTables>().err(), Some(NotTables));
    assert_eq!(digits.concat().replace('6', "g").parse::<ScrambleTables>().err(), Some(NotTables));
    let mut twice = tables();
    twice[20] = twice[21];
    assert_eq!(ScrambleTables::new(&twice).err(), Some(NotTables));
    assert_eq!(format!("{read:?}"), "ScrambleTables(..)");
}

#[test]
fn a_file_that_the_tables_do_not_open_is_refused_by_name() {
    let good = scrambled(&made(Packing::Lz4));
    let refused = |bytes: &[u8]| archives(&bytes, Some(&held())).expect_err("is refused");
    let mut other = tables();
    other[60] ^= 1;
    let other = ScrambleTables::new(&other).expect("are tables");
    assert_eq!(archives(&&good[..], Some(&other)).err(), Some(Refused::NoKey(None)));
    assert_eq!(archives(&&good[..], None).err(), Some(Refused::NoKey(None)));
    assert_eq!(refused(b"UnityFS\0"), Refused::Magic);
    assert_eq!(refused(b""), Refused::Magic);
    assert_eq!(refused(b"mhy0\0\0\0\0"), Refused::unsupported("a scrambled archive marked mhy0"));
    assert_eq!(refused(&[&b"mhy1\x33\0\0\0"[..], &[0; 60]].concat()), Refused::Malformed("the size of an archive's head"));
    assert_eq!(refused(&good[..good.len() - 1]), Refused::Short);
    let mut damaged = good.clone();
    damaged[12..28].fill(0);
    for more in [b"more", &damaged[..]] {
        assert_eq!(refused(&[&good[..], more].concat()), Refused::Malformed("what follows an archive"));
    }
}

#[test]
fn a_list_that_does_not_add_up_is_refused() {
    let file = [&b"a"[..], &[0; 0x104 + 14]].concat();
    let [none, one] = [0, 1].map(|count| [0, 0, count, 0, 0, 0]);
    let refused = |list: &[&[u8]]| list::listing(&list.concat(), Codec::Lz4).expect_err("is refused");
    assert_eq!(refused(&[&one, &file[1..]]), Refused::Malformed("a count"));
    assert_eq!(refused(&[&one, &[b'a'; 0x105 + 14]]), Refused::Malformed("the name of a file"));
    assert_eq!(refused(&[&one, &file, &none, &[0]]), Refused::Malformed("the length of an archive's list"));
    assert_eq!(refused(&[&none, &one, &[0, 0, 27, 0, 0, 0], &[0; 7]]), Refused::Malformed("a block's size"));
}

#[test]
fn a_damaged_block_is_refused() {
    let mut bytes = scrambled(&made(Packing::Lz4));
    let len = bytes.len();
    bytes[len - 180..].fill(0);
    let source = &bytes[..];
    let archives = archives(&source, Some(&held())).expect("reads");
    let entry = archives[0].find("CAB-1.resS").expect("holds it");
    assert_eq!(Contents::new(&archives[0], &source, &mut Unpacker::default()).member(entry).range(890, 10, &mut Vec::new()), Err(Refused::Corrupt));
}

#[test]
fn a_source_is_read_forward() {
    struct Placed(Vec<u8>, Mutex<Vec<u64>>);
    impl ReadAt for Placed {
        fn read_at(&self, offset: u64, out: &mut [u8]) -> std::io::Result<()> {
            self.1.lock().expect("is whole").push(offset);
            self.0.read_at(offset, out)
        }

        fn len(&self) -> u64 {
            self.0.len() as u64
        }
    }
    let source = Placed(scrambled(&made(Packing::Lz4)).repeat(3), Mutex::default());
    list::archives(&source, Some(&held()), &mut Unpacker::default(), &mut |archive, unpacker| {
        let entry = archive.entries().next().expect("holds one");
        Contents::new(&archive, &source, unpacker).member(entry).range(0, 1, &mut Vec::new())
    }).expect("reads");
    let places = source.1.into_inner().expect("is whole");
    assert!(places.len() > 6 && places.is_sorted(), "{places:?}");
}
