// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::io;
use std::sync::atomic::{AtomicUsize, Ordering};

use read_at::ReadAt;
use urtext_blocks::Codec;
use urtext_cursor::{Ranges, Refused};
use urtext_unity_fixtures::{patterned, Archive as Made, Packing};

use crate::{Archive, Contents, Listing, Unpacker};

const PACKINGS: [Option<Packing>; 3] = [None, Some(Packing::Lz4), Some(Packing::Lzma)];
// The number of bytes in the file of `Made::hats` that is no serialized file. It ends in the content's last block.
const LEN: usize = 900;

struct Counted<'a>(&'a [u8], AtomicUsize);

impl ReadAt for Counted<'_> {
    fn read_at(&self, offset: u64, out: &mut [u8]) -> io::Result<()> {
        self.1.fetch_add(1, Ordering::Relaxed);
        self.0.read_at(offset, out)
    }

    fn len(&self) -> u64 {
        ReadAt::len(self.0)
    }
}

fn refused(bytes: &[u8]) -> Refused {
    Archive::read(&bytes, &mut Unpacker::default()).expect_err("is refused")
}

// Changes the one place in `bytes` that holds `from`.
fn with(bytes: &[u8], from: &[u8], to: &[u8]) -> Vec<u8> {
    let places: Vec<_> = (0..bytes.len()).filter(|&at| bytes[at..].starts_with(from)).collect();
    assert_eq!(places.len(), 1);
    let mut bytes = bytes.to_vec();
    bytes[places[0]..places[0] + to.len()].copy_from_slice(to);
    bytes
}

#[test]
fn every_file_of_an_archive_reads_back_however_it_is_laid_out() {
    let data = patterned(LEN, 3);
    let cases = [6, 7, 8].into_iter().flat_map(|version| PACKINGS.map(|packing| (version, packing)));
    for ((version, packing), list_last, padded) in cases.flat_map(|case| [(false, false), (false, true), (true, false), (true, true)].map(|(last, padded)| (case, last, padded))) {
        let made = Made { version, list_last, padded, ..Made::hats(packing, &data) };
        let what = format!("version {version}, {packing:?}, list last {list_last}, padded {padded}");
        let bytes = [made.bytes(), vec![7; 40]].concat();
        let (source, mut out) = (&bytes[..], Vec::new());
        let archive = Archive::read(&source, &mut Unpacker::default()).unwrap_or_else(|why| panic!("{what}: {why}"));
        assert_eq!(archive.engine(), "2019.4.41f1");
        assert_eq!(archive.entries().map(|entry| (entry.path(), entry.is_serialized())).collect::<Vec<_>>(), [("CAB-1", true), ("CAB-1.resS", false)]);
        let mut unpacker = Unpacker::default();
        let mut contents = Contents::new(&archive, &source, &mut unpacker);
        for (path, want) in &made.files {
            let mut member = contents.member(archive.find(path).expect("holds it"));
            member.range(0, want.len(), &mut out).expect("reads");
            assert!(member.len() == want.len() as u64 && out == *want, "{what}");
        }
    }
}

#[test]
fn any_part_of_a_file_reads_as_that_part() {
    let data = patterned(LEN, 3);
    for (packing, raw) in PACKINGS.map(|packing| (packing, Vec::new())).into_iter().chain([vec![4], vec![4, 5], vec![3, 6]].map(|raw| (Some(Packing::Lz4), raw))) {
        let bytes = Made { raw, ..Made::hats(packing, &data) }.bytes();
        let source = &bytes[..];
        let archive = Archive::read(&source, &mut Unpacker::default()).expect("reads");
        let (mut unpacker, mut out) = (Unpacker::default(), Vec::new());
        let mut contents = Contents::new(&archive, &source, &mut unpacker);
        let mut member = contents.member(archive.find("CAB-1.resS").expect("holds it"));
        for from in (0..=LEN).step_by(50) {
            for to in (from..=LEN).step_by(25) {
                member.range(from as u64, to - from, &mut out).expect("reads");
                assert_eq!(out, data[from..to], "{packing:?} {from}..{to}");
            }
        }
        for (from, len) in [(0, LEN + 1), (LEN as u64 + 1, 0), (u64::MAX, 2)] {
            assert_eq!(member.range(from, len, &mut out), Err(Refused::Short));
        }
    }
}

#[test]
fn a_file_is_read_from_the_source_at_once_and_the_block_of_its_last_part_no_more() {
    for packing in PACKINGS {
        let bytes = Made::hats(packing, &patterned(LEN, 3)).bytes();
        let source = Counted(&bytes, AtomicUsize::new(0));
        let archive = Archive::read(&source, &mut Unpacker::default()).expect("reads");
        let (mut unpacker, mut out, opened) = (Unpacker::default(), Vec::new(), source.1.load(Ordering::Relaxed));
        let mut contents = Contents::new(&archive, &source, &mut unpacker);
        let mut member = contents.member(archive.find("CAB-1.resS").expect("holds it"));
        member.range(0, LEN - 1, &mut out).expect("reads");
        assert_eq!(source.1.load(Ordering::Relaxed) - opened, 1, "{packing:?}");
        for from in LEN - 20..LEN {
            member.range(from as u64, 1, &mut out).expect("reads");
        }
        assert_eq!(source.1.load(Ordering::Relaxed) - opened, if packing.is_none() { 21 } else { 1 }, "{packing:?}");
    }
}

#[test]
fn parts_of_two_blocks_by_turns_read_each_block_once() {
    for packing in PACKINGS.into_iter().flatten() {
        let content = patterned(LEN, 3);
        let bytes = Made { block: 200, ..Made::hats(Some(packing), &content) }.bytes();
        let source = Counted(&bytes, AtomicUsize::new(0));
        let archive = Archive::read(&source, &mut Unpacker::default()).expect("reads");
        let (mut unpacker, mut out, opened) = (Unpacker::default(), Vec::new(), source.1.load(Ordering::Relaxed));
        let mut contents = Contents::new(&archive, &source, &mut unpacker);
        let mut member = contents.member(archive.find("CAB-1.resS").expect("holds it"));
        for from in [0, LEN - 1].repeat(5) {
            member.range(from as u64, 1, &mut out).expect("reads");
            assert_eq!(out, content[from..][..1]);
        }
        assert_eq!(source.1.load(Ordering::Relaxed) - opened, 2, "{packing:?}");
        assert!((201..=400).contains(&unpacker.decoded()), "{packing:?}: each block once, the last a short one");
    }
}

#[test]
fn a_kept_block_within_a_longer_part_is_not_decoded_again() {
    let content = patterned(LEN, 3);
    let good = Made { block: 200, ..Made::hats(Some(Packing::Lz4), &content) }.bytes();
    let archive = Archive::read(&&good[..], &mut Unpacker::default()).expect("reads");
    let (entry, mut unpacker, mut out) = (archive.find("CAB-1.resS").expect("holds it"), Unpacker::default(), Vec::new());
    let kept = archive.holding(entry.file.at + 500);
    let mut damaged = good.clone();
    damaged[archive.blocks[kept].stored as usize..archive.blocks[kept + 1].stored as usize].fill(0xff);
    let mut read = |source: &[u8], from: u64, len: usize, unpacker: &mut Unpacker| Contents::new(&archive, &source, unpacker).member(entry).range(from, len, &mut out).map(|()| out.clone());
    assert!(read(&damaged, 0, LEN, &mut Unpacker::default()).is_err());
    read(&good, 500, 1, &mut unpacker).expect("reads");
    assert_eq!(read(&damaged, 0, LEN, &mut unpacker), Ok(content));
}

#[test]
fn an_entry_of_another_archive_is_refused() {
    let bytes = Made::hats(None, &patterned(LEN, 3)).bytes();
    let source = &bytes[..];
    let [archive, other] = [(); 2].map(|()| Archive::read(&source, &mut Unpacker::default()).expect("reads"));
    let (mut unpacker, entry) = (Unpacker::default(), other.find("CAB-1.resS").expect("holds it"));
    let read = Contents::new(&archive, &source, &mut unpacker).member(entry).range(0, LEN, &mut Vec::new());
    assert_eq!(read, Err(Refused::Missing("the archive that holds CAB-1.resS".into())));
}

#[test]
fn a_damaged_block_is_refused_and_the_others_still_read() {
    let made = Made::hats(Some(Packing::Lz4), &patterned(LEN, 3));
    let mut bytes = made.bytes();
    let len = bytes.len();
    bytes[len - 150..].fill(0xff);
    let source = &bytes[..];
    let archive = Archive::read(&source, &mut Unpacker::default()).expect("reads");
    let (mut unpacker, mut out) = (Unpacker::default(), Vec::new());
    let mut contents = Contents::new(&archive, &source, &mut unpacker);
    let mut member = contents.member(archive.find("CAB-1.resS").expect("holds it"));
    member.range(0, 10, &mut out).expect("reads");
    assert_eq!(member.range(890, 10, &mut out), Err(Refused::Corrupt));
    assert_eq!(member.range(0, LEN, &mut out), Err(Refused::Corrupt));
    assert!(out.is_empty());
    member.range(0, 10, &mut out).expect("reads");
    assert_eq!(out, made.files[1].1[..10]);
}

#[test]
fn what_is_no_archive_of_a_version_read_here_is_refused_by_name() {
    let made = |version| Made { version, files: vec![("a.bin", vec![5; 10])], ..Made::hats(None, &[]) }.bytes();
    let good = made(7);
    let flags = |flags: u32, version| {
        with(&made(version), &(0x40u32 | u32::from(version > 6) << 9).to_be_bytes(), &flags.to_be_bytes())
    };
    assert_eq!(refused(b"UnityRaw\0\0\0\0\x03"), Refused::unsupported("an archive older than UnityFS"));
    assert_eq!(refused(b"no archive\0"), Refused::Magic);
    assert_eq!(refused(&with(&good, b"FS\0\0\0\0\x07", b"FS\0\0\0\0\x09")), Refused::Version(9));
    assert_eq!(refused(&good[..good.len() - 1]), Refused::Short);
    for (stated, version) in [(0x440, 7), (0x1040, 8), (0x240, 6)] {
        assert_eq!(refused(&flags(stated, version)), Refused::unsupported("an encrypted archive"));
    }
    assert_eq!(refused(&flags(0x44, 7)), Refused::Compression("type 4".into()));
    let block = |flags: u16| {
        let good = Made { packing: None, padded: false, ..Made::hats(None, &[]) };
        let made = Made { version: 6, files: vec![("a.bin", vec![5; 10])], ..good }.bytes();
        with(&made, &[[0, 0, 0, 10, 0, 0, 0, 10], [0, 0, 0, 0, 0, 1, 0, 0]].concat(), &[&[0, 0, 0, 10, 0, 0, 0, 10][..], &flags.to_be_bytes()].concat())
    };
    assert_eq!(refused(&block(4)), Refused::Compression("type 4".into()));
    assert_eq!(refused(&block(0x100)), Refused::unsupported("an encrypted archive"));
}

#[test]
fn an_archive_whose_parts_do_not_add_up_is_refused() {
    let size = 10u64.to_be_bytes();
    let made = Made { padded: false, files: vec![("a.bin", vec![5; 10]), ("b.bin", vec![6; 30])], ..Made::hats(None, &[]) };
    let good = made.bytes();
    let place = [10u64.to_be_bytes(), 30u64.to_be_bytes()].concat();
    let placed = |at: u64, size: u64| with(&good, &place, &[at.to_be_bytes(), size.to_be_bytes()].concat());
    assert_eq!(refused(&placed(11, 30)), Refused::Malformed("the place of a file"));
    assert_eq!(refused(&placed(u64::MAX, 30)), Refused::Malformed("the place of a file"));
    assert_eq!(refused(&placed(9, 1)), Refused::Malformed("the place of a file"), "it overlaps another");
    assert!(Archive::read(&&placed(9, 0)[..], &mut Unpacker::default()).is_ok(), "one without bytes overlaps none");
    let block = [40u32.to_be_bytes(), 40u32.to_be_bytes()].concat();
    assert_eq!(refused(&with(&good, &block, &41u32.to_be_bytes())), Refused::Malformed("a block's size"));
    assert_eq!(refused(&with(&good, &block, &[39u32.to_be_bytes(), 39u32.to_be_bytes()].concat())), Refused::Malformed("an archive's length"));
    assert_eq!(refused(&with(&good, &[&[0, 0, 0, 2][..], &[0; 8], &size].concat(), &[1, 0])), Refused::Malformed("a count"));
}

#[test]
fn a_list_that_takes_far_more_than_it_was_packed_into_is_refused() {
    let packed = Packing::Lzma.pack(&[0; 1 << 20]);
    let unpacked = |size| Listing::unpack(&mut Unpacker::default(), Some(Codec::Lzma), &packed, size).map(|list| list.len());
    assert_eq!(unpacked(1 << 20), Err(Refused::Malformed("the size of an archive's list")));
}

#[test]
fn files_are_given_in_the_order_they_are_stored() {
    let made = Archive::read(&&Made { backwards: true, ..Made::hats(None, &[1; 9]) }.bytes()[..], &mut Unpacker::default()).expect("reads");
    assert_eq!(made.entries().map(|entry| entry.path()).collect::<Vec<_>>(), ["CAB-1", "CAB-1.resS"]);
}
