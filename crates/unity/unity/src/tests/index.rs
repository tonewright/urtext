// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use read_at::ReadAt;
use urtext_archive::Unpacker;
use urtext_cursor::Refused;
use urtext_sealed::sealed;
use urtext_scrambled::ScrambleTables;
use urtext_trees::Trees;
use urtext_unity_fixtures::{scrambled, tables, Archive, Node, Packing, Serialized, Typed, Recorded};

use crate::files::{SerializedFile, WINDOW};
use crate::index::{Place, FORM, MARK};
use crate::{Asset, Catalogue, Page, Wanted};

const HATS: [i32; 2] = [28, 114];

fn page_of(name: &str, bytes: &[u8], wanted: &Wanted, trees: &Trees) -> Result<Page, Refused> {
    let tables = ScrambleTables::new(&tables()).expect("are tables");
    Page::read(name, &bytes, wanted, Some(&tables), trees, &mut Unpacker::default())
}

fn page(name: &str, bytes: &[u8]) -> Page {
    page_of(name, bytes, &Wanted::new(HATS), &Trees::default()).expect("reads")
}

fn catalogue(pages: &[&Page]) -> Catalogue {
    Catalogue::new(pages.iter().map(|&page| page.clone()).collect()).expect("fits")
}

fn shown<'c>(asset: Asset<'c>) -> (i64, i32, &'c str, &'c str) {
    (asset.id, asset.class, asset.name, asset.path)
}

#[test]
fn the_wanted_objects_of_every_kind_of_file_are_listed_by_name() {
    let [hats, wide] = [Archive::hats(Some(Packing::Lz4), &[7; 90]), Archive::of(vec![("CAB-2.resS", vec![1; 40]), ("CAB-2", Serialized::hats(22).bytes())])];
    let two = [scrambled(&hats), vec![0; 30], scrambled(&wide)].concat();
    let both = [(9, 114, "Fedora", ""), (-4, 28, "Cap", "")];
    let files = [("level0", Serialized::hats(21).bytes(), 1), ("a.bundle", hats.bytes(), 1), ("a.blk", two.clone(), 2)];
    for (name, bytes, holding) in files {
        let listed = catalogue(&[&page(name, &bytes)]);
        assert_eq!(listed.assets().map(shown).collect::<Vec<_>>(), both.repeat(holding), "{name}");
        assert_eq!((listed.len(), listed.unread().count()), (2 * holding, 0));
    }
    let listed = catalogue(&[&page("a.blk", &two)]);
    let places: Vec<_> = ["CAB-1", "archive:/CAB-2/cab-2", "CAB-2.resS"].iter().map(|name| listed.place(listed.files_named(name).next().expect("is listed"))).collect();
    let second = scrambled(&hats).len() as u64 + 30;
    assert_eq!(places, [(0, 0), (second, 1), (second, 0)].map(|(at, entry)| Ok(Place::Archived { page: 0, at, entry })));
    let raw = catalogue(&[&page("sharedassets0.assets.resS", &[1; 50])]);
    assert_eq!((raw.len(), raw.place(raw.files_named("sharedassets0.assets.resS").next().expect("is listed"))), (0, Ok(Place::Loose { page: 0, name: "sharedassets0.assets.resS" })));
    assert_eq!(page_of("notes.txt", &[1; 50], &Wanted::default(), &Trees::default()).err(), Some(Refused::Magic));
}

#[test]
fn an_object_with_a_path_is_listed_whatever_its_class() {
    let bytes = Serialized::bundled(&[("assets/hats/fedora.prefab", 0, 9), ("assets/lost", 0, 77), ("assets/another file's", 1, -4), ("assets/none", 0, 0)]).bytes();
    let read = |wanted: Wanted| {
        let page = page_of("level0", &bytes, &wanted, &Trees::default()).expect("reads");
        catalogue(&[&page]).assets().map(|asset| (asset.id, asset.name.to_string(), asset.path.to_string())).collect::<Vec<_>>()
    };
    assert_eq!(read(Wanted::default()), []);
    assert_eq!(read(Wanted::default().with_paths()), [(9, "Fedora".into(), "assets/hats/fedora.prefab".into())]);
    assert_eq!(read(Wanted::new([28]).with_paths()).last(), Some(&(-4, "Cap".into(), String::new())));
}

#[test]
fn a_name_of_any_length_is_read() {
    for len in [0, 251, 252, 253, 5000] {
        let name = "x".repeat(len);
        let listed = catalogue(&[&page("level0", &Serialized::hats(21).of_one(3, &name).bytes())]);
        assert_eq!(listed.asset(0).map(shown), Some((3, 28, &name[..], "")));
    }
}

#[test]
fn a_page_is_current_until_a_tree_it_lacked_is_known_or_other_objects_are_wanted() {
    let (trees, wanted) = (Trees::default(), Wanted::new(HATS));
    let bytes = Serialized { trees: false, ..Serialized::hats(21) }.bytes();
    let lacking = page_of("level0", &bytes, &wanted, &trees).expect("reads");
    assert_eq!(catalogue(&[&lacking]).assets().map(shown).collect::<Vec<_>>(), [(9, 114, "", ""), (-4, 28, "", "")]);
    assert!(lacking.is_current(&wanted, &trees));
    page_of("level1", &Serialized::hats(21).bytes(), &wanted, &trees).expect("reads");
    assert!(!lacking.is_current(&wanted, &trees));
    let named = page_of("level0", &bytes, &wanted, &trees).expect("reads");
    assert_eq!(catalogue(&[&named]).asset(0).map(shown), Some((9, 114, "Fedora", "")));
    assert!(named.is_current(&Wanted::new([114, 28, 28]), &trees));
    assert!(!named.is_current(&Wanted::new([28]), &trees) && !named.is_current(&wanted.with_paths(), &trees));
}

#[test]
fn a_page_is_current_while_the_layouts_it_was_read_by_are_the_ones_supplied() {
    let (wanted, bytes) = (Wanted::new([28]), Serialized { trees: false, ..Serialized::hats(21) }.bytes());
    let kind = SerializedFile::read(&mut &bytes[..], &Trees::default()).expect("reads").kinds().iter().find(|kind| kind.class == 28).copied().expect("has a cap");
    let known = Trees::default();
    page_of("level1", &Serialized::hats(21).bytes(), &wanted, &known).expect("reads");
    let right = known.layout(&kind).expect("is kept");
    let supplied = |text: &str| {
        let trees = Trees::default();
        trees.supply(text).expect("is a layout");
        trees
    };
    let (right, wrong) = (supplied(&right), supplied(&right.replace("m_Name", "m_Nome")));
    for (trees, name) in [(&right, "Cap"), (&wrong, "")] {
        let page = page_of("level0", &bytes, &wanted, trees).expect("reads");
        assert_eq!(catalogue(&[&page]).asset(0).map(shown), Some((-4, 28, name, "")));
        let current = [&right, &wrong, &Trees::default(), &known].map(|trees| page.is_current(&wanted, trees));
        assert_eq!(current, [name == "Cap", name.is_empty(), false, false]);
    }
}

#[test]
fn a_file_that_cannot_be_read_is_listed_as_such_unless_the_source_failed() {
    let mut damaged = Serialized::hats(21).bytes();
    damaged[8..12].copy_from_slice(&99u32.to_be_bytes());
    let bytes = Archive::of(vec![("CAB-1", damaged), ("CAB-2", Serialized::hats(21).bytes())]).bytes();
    let listed = catalogue(&[&page("a.bundle", &bytes)]);
    assert_eq!((listed.len(), listed.unread().collect::<Vec<_>>()), (2, listed.files_named("CAB-1").collect()));

    // A bundle that is damaged gives no paths, and costs its file nothing else.
    let mut hats = Serialized::bundled(&[("assets/fedora", 0, 9)]);
    hats.objects[2].2.push(0);
    let page = page_of("level0", &hats.bytes(), &Wanted::new(HATS).with_paths(), &Trees::default()).expect("reads");
    assert_eq!(catalogue(&[&page]).assets().map(shown).collect::<Vec<_>>(), [(9, 114, "Fedora", ""), (-4, 28, "Cap", "")]);

    struct Failing<'a>(&'a [u8], u64);
    impl ReadAt for Failing<'_> {
        fn read_at(&self, offset: u64, out: &mut [u8]) -> std::io::Result<()> {
            if offset + out.len() as u64 > self.1 { Err(std::io::ErrorKind::TimedOut.into()) } else { self.0.read_at(offset, out) }
        }
        fn len(&self) -> u64 {
            self.0.len() as u64
        }
    }
    let failing = Failing(&bytes, bytes.len() as u64 - 20);
    let read = Page::read("a.bundle", &failing, &Wanted::new(HATS), None, &Trees::default(), &mut Unpacker::default());
    assert_eq!(read.err(), Some(Refused::Io(std::io::ErrorKind::TimedOut)));
}

#[test]
fn a_saved_page_comes_back_and_one_that_does_not_add_up_is_refused() {
    let made = page("a.bundle", &Archive::hats(Some(Packing::Lz4), &[7; 90]).bytes());
    let back = Page::saved(made.bytes()).expect("reads");
    assert_eq!(catalogue(&[&back]).assets().collect::<Vec<_>>(), catalogue(&[&made]).assets().collect::<Vec<_>>());
    assert_eq!((back.bytes(), back.source_len()), (made.bytes(), made.source_len()));
    assert_eq!(Page::saved(&made.bytes()[..60]).err(), Some(Refused::Malformed("what was saved")));
    // After its size, it wants two classes, lacks no tree, is not loose, and has read every file.
    let body = &made.bytes()[12..];
    let archives = 8 + 1 + 4 + 8 + 4 + 4 + 4;
    let (files, assets, text) = (archives + 4 + 12, archives + 4 + 12 + 4 + 24, body.len() - 9);
    let changes = [(archives + 12, 3), (files + 4 + 8, 3), (files + 4 + 20, 1), (assets + 4 + 12, 200), (assets + 4 + 16, 5), (text, 0xff)];
    for (at, to) in changes {
        let mut body = body.to_vec();
        body[at] = to;
        assert_eq!(Page::saved(sealed(MARK, FORM, |out| out.extend(body))).err(), Some(Refused::Malformed("a saved page")), "{at}");
    }
    assert_eq!(Page::saved(sealed(MARK, FORM + 1, |out| out.extend(body))).err(), Some(Refused::Version(FORM + 1)));
}

#[test]
fn a_page_that_changes_has_a_new_form() {
    let mut damaged = Serialized::hats(21).bytes();
    damaged[8..12].copy_from_slice(&99u32.to_be_bytes());
    let made = Archive { backwards: true, ..Archive::of(vec![("CAB-0", Serialized { trees: false, ..Serialized::hats(21) }.bytes()), ("CAB-1", damaged), ("CAB-2", Serialized::hats(21).bytes())]) };
    assert_eq!((FORM, cityhasher::hash::<u64>(page("a.bundle", &made.bytes()).bytes())), (3, 7_369_131_267_270_562_985));
}

#[test]
fn a_later_file_replaces_those_of_its_name() {
    let one = |id, name: &str| Serialized::hats(21).of_one(id, name).bytes();
    let base = page("a.bundle", &Archive::of(vec![("CAB-1", one(1, "Cap")), ("CAB-2", one(2, "Top"))]).bytes());
    let update = page("b.bundle", &Archive::of(vec![("CAB-1", one(1, "Bowler"))]).bytes());
    let listed = catalogue(&[&base, &page("level0", &one(3, "Beret")), &update]);
    let all: Vec<_> = listed.assets().map(|asset| (asset.name, asset.replaced)).collect();
    assert_eq!(all, [("Cap", true), ("Top", false), ("Beret", false), ("Bowler", false)]);
    assert_eq!((0..5).map(|n| listed.asset(n)).collect::<Vec<_>>(), listed.assets().map(Some).chain([None]).collect::<Vec<_>>());
    let named: Vec<_> = listed.files_named("archive:/CAB-1/CAB-1").collect();
    assert_eq!(named, [3, 0].map(|n| listed.asset(n).expect("is listed").file));
    assert_eq!(listed.files_named("CAB-3").len(), 0);
    let another = catalogue(&[&update, &base]);
    assert_eq!(another.place(named[0]), Err(Refused::Missing("the catalogue that lists this file".into())));
    assert_eq!((catalogue(&[]).len(), catalogue(&[]).asset(0)), (0, None));
}

#[test]
fn objects_that_alternate_between_two_blocks_do_not_decode_a_block_each() {
    let read = |bundles: i64| {
        let mut file = Serialized::bundled(&[("assets/hat", 0, 9)]);
        let bundle = file.objects.pop().expect("the bundle").2;
        // In the order they are stored, the numbers are 0, 2, 4 and on, and then 1, 3, 5 and on. Each half has a block, too
        // long to be read ahead whole.
        for half in 0..2 {
            file.objects.push((90 + half, 0, noise(WINDOW * 2)));
            file.objects.extend((half..bundles).step_by(2).map(|id| (100 + id, 2, bundle.clone())));
        }
        let bytes = file.bytes();
        let block = bytes.len() - WINDOW * 2 - bundles as usize / 2 * bundle.len().next_multiple_of(8);
        let packed = Archive { block, ..Archive::of(vec![("CAB-1", bytes)]) }.bytes();
        let source = Recorded::new(&packed[..]);
        Page::read("a.bundle", &source, &Wanted::new([142]).with_paths(), None, &Trees::default(), &mut Unpacker::default()).expect("reads");
        source.reads().len()
    };
    assert_eq!(read(80), read(8));
}

#[test]
fn small_archives_and_objects_without_a_name_cost_no_read_each() {
    let reads = |bytes: &[u8]| {
        let (source, tables) = (Recorded::new(bytes), ScrambleTables::new(&tables()).expect("are tables"));
        let page = Page::read("level0", &source, &Wanted::new(HATS), Some(&tables), &Trees::default(), &mut Unpacker::default()).expect("reads");
        (page.assets(), source.reads().len())
    };
    let small = scrambled(&Archive::hats(Some(Packing::Lz4), &[7; 90])).repeat(10);
    assert!(small.len() < WINDOW);
    assert_eq!(reads(&small), (20, 1));
    // An archive that begins at the end of a window is not read again for its start.
    let many = small.repeat(20);
    let (assets, windows) = reads(&many);
    assert!(assets == 400 && windows <= many.len().div_ceil(WINDOW) * 3 / 2, "{windows}");
    let nodes = vec![Node::new(0, "Shader", "Base", -1), Node::new(1, "int", "m_Hat", 4)];
    let kinds = vec![Typed { class: 28, hash: [1; 16], nodes }];
    let nameless = Serialized { kinds, objects: (0..30).map(|id| (id, 0, vec![0; WINDOW])).collect(), ..Serialized::default() };
    assert_eq!(reads(&nameless.bytes()), (30, 1));
}

// Bytes that do not pack.
fn noise(len: usize) -> Vec<u8> {
    let mut state = 1u64;
    (0..len).map(|_| {
        state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        (state >> 56) as u8
    }).collect()
}
