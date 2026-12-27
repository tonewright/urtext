// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use urtext_unity_fixtures::{scrambled, tables, Archive, Serialized};

use crate::{Asset, Game, Indexer, Page, Reference, Refused, ScrambleTables, Trees, Unpacker, Value, Wanted};

type Files = Vec<(&'static str, Vec<u8>)>;

fn indexer() -> Indexer {
    Indexer::new(Wanted::new([28])).with_tables(ScrambleTables::new(&tables()).expect("are tables"))
}

fn game(files: &Files) -> Game<Vec<u8>> {
    let (indexer, mut unpacker) = (indexer(), Unpacker::default());
    let pages = files.iter().map(|(name, bytes)| (bytes.clone(), indexer.page(name, bytes, &mut unpacker).expect("reads"))).collect();
    indexer.game(pages).expect("fits")
}

fn named<'g>(game: &'g Game<Vec<u8>>, name: &str) -> Asset<'g> {
    game.catalogue().assets().find(|asset| asset.name == name).expect("is listed")
}

fn file(id: i64, name: &str, externals: Vec<&'static str>) -> Vec<u8> {
    Serialized { externals, ..Serialized::hats(21) }.of_one(id, name).bytes()
}

fn archive(files: Files) -> Vec<u8> {
    scrambled(&Archive::of(files))
}

#[test]
fn an_asset_is_read_from_a_game_and_from_its_saved_index() {
    let files = vec![("level0", Serialized::hats(21).bytes()), ("a.blk", [archive(vec![("CAB-0", vec![1; 40])]), archive(vec![("CAB-1", Serialized { trees: false, ..Serialized::hats(21) }.bytes())])].concat())];
    let made = game(&files);
    let pages = made.catalogue().pages().iter().zip(&files).map(|(page, (_, bytes))| (bytes.clone(), Page::saved(page.bytes()).expect("reads"))).collect();
    let saved = indexer().with_trees(Trees::saved(&made.trees().bytes()).expect("reads")).game(pages).expect("fits");
    for game in [&made, &saved] {
        let mut unpacker = Unpacker::default();
        for asset in game.catalogue().assets() {
            let opened = game.open(asset.file, &mut unpacker).expect("opens");
            let loaded = game.load(&opened, asset.id, &mut unpacker).expect("reads");
            assert!(matches!(loaded.fields().expect("fits").get("m_Name"), Some(Value::Text("Cap"))), "{}", opened.name());
        }
        assert_eq!(game.catalogue().len(), 2);
    }
}

#[test]
fn a_reference_is_followed_to_the_last_file_that_holds_its_object() {
    let from = file(1, "Coat", vec!["archive:/CAB-2/CAB-2", "Library/HATS", "archive:/CAB-9/CAB-9"]);
    let files = vec![
        ("a.blk", archive(vec![("CAB-1", from), ("CAB-3", file(1, "Glove", vec![]))])),
        ("b.blk", archive(vec![("CAB-2", file(5, "Old", vec![]))])),
        ("c.blk", archive(vec![("CAB-2", file(5, "New", vec![]))])),
        ("d.blk", archive(vec![("CAB-2", file(6, "Other", vec![]))])),
        ("hats", file(7, "Loose", vec![])),
    ];
    let (game, mut unpacker) = (game(&files), Unpacker::default());
    let coat = game.open(named(&game, "Coat").file, &mut unpacker).expect("opens");
    let mut follow = |file, id| game.follow(&coat, Reference { file, id }, &mut unpacker).map(|to| (to.file.id(), to.id, to.copies));
    let at = |name| named(&game, name).file;
    assert_eq!(follow(1, 5), Ok((at("New"), 5, 3)));
    assert_eq!(follow(1, 6), Ok((at("Other"), 6, 3)));
    assert_eq!(follow(2, 7), Ok((at("Loose"), 7, 1)));
    assert_eq!(follow(0, 1), Ok((at("Coat"), 1, 1)));
    let missing = |file: &str, id| Err(Refused::Missing(format!("a file named {file} that holds object {id}").into()));
    assert_eq!(follow(1, 8), missing("archive:/CAB-2/CAB-2", 8));
    assert_eq!(follow(3, 5), missing("archive:/CAB-9/CAB-9", 5));
    assert_eq!(follow(0, 8), missing("CAB-1", 8));
    assert_eq!(follow(4, 5), Err(Refused::Malformed("the file of a reference")));
}

#[test]
fn the_file_in_the_same_archive_comes_before_a_later_one() {
    let with = |name, data: u8| vec![("CAB-1", file(1, name, vec!["archive:/CAB-1/CAB-1.resS"])), ("CAB-1.resS", vec![data; 30])];
    let files = vec![("a.blk", archive(with("Cap", 3))), ("b.blk", archive(with("Bowler", 4))), ("CAB-1.resS", vec![5; 30])];
    let (game, mut unpacker, mut out) = (game(&files), Unpacker::default(), Vec::new());
    for (name, data) in [("Cap", 3), ("Bowler", 4)] {
        let opened = game.open(named(&game, name).file, &mut unpacker).expect("opens");
        game.stream(&opened, "archive:/CAB-1/CAB-1.resS", 10..25, &mut unpacker, &mut out).expect("reads");
        assert_eq!(out, [data; 15]);
        assert_eq!(game.stream(&opened, "CAB-1.resS", 10..31, &mut unpacker, &mut out), Err(Refused::Short));
        assert_eq!(game.stream(&opened, "CAB-5.resS", 0..1, &mut unpacker, &mut out), Err(Refused::Missing("CAB-5.resS".into())));
    }
}

#[test]
fn a_file_that_changed_since_it_was_indexed_is_refused() {
    let (indexer, bytes) = (indexer(), file(1, "Cap", vec![]));
    let page = indexer.page("level0", &bytes, &mut Unpacker::default()).expect("reads");
    assert!(indexer.is_current(&page));
    assert_eq!(indexer.game(vec![(&bytes[1..], page)]).err(), Some(Refused::Malformed("the size of a file since it was indexed")));
}

#[test]
fn the_other_files_of_a_name_are_opened_only_if_they_are_needed() {
    let damaged = |id, name| [archive(vec![("CAB-2", file(id, name, vec![]))]), archive(vec![("pad.bin", vec![0; 90])])].concat();
    let whole = archive(vec![("CAB-1", file(1, "Coat", vec!["CAB-2", "CAB-3"])), ("CAB-2", file(5, "Near", vec![]))]);
    let mut files = vec![("a.blk", damaged(6, "Old")), ("b.blk", whole)];
    files.extend((0..70).map(|_| ("c.blk", archive(vec![("CAB-3", file(5, "Many", vec![])), ("CAB-2", file(7, "Late", vec![]))]))));
    let (indexer, mut unpacker) = (indexer(), Unpacker::default());
    let mut pages: Vec<_> = files.iter().map(|(name, bytes)| (bytes.clone(), indexer.page(name, bytes, &mut unpacker).expect("reads"))).collect();
    pages[0].0[..200].fill(0);
    let game = indexer.game(pages).expect("fits");
    let coat = game.open(game.catalogue().assets().find(|asset| asset.name == "Coat").expect("is listed").file, &mut unpacker).expect("opens");
    let mut follow = |file, id| game.follow(&coat, Reference { file, id }, &mut unpacker).map(|to| (to.file.name().to_string(), to.id, to.copies));
    assert_eq!(follow(1, 5), Ok(("CAB-2".into(), 5, 72)));
    assert_eq!(follow(1, 7), Ok(("CAB-2".into(), 7, 72)));
    assert!(matches!(follow(2, 6), Err(Refused::Unsupported(_))));
}

#[test]
fn what_another_game_opened_is_refused() {
    let one = game(&vec![("level0", file(1, "Cap", vec![]))]);
    let two = game(&vec![("level0", file(1, "Cap", vec![])), ("level1", file(2, "Bowler", vec!["level0"]))]);
    let (mut unpacker, mut out) = (Unpacker::default(), Vec::new());
    let opened = two.open(named(&two, "Bowler").file, &mut unpacker).expect("opens");
    let refused = Refused::Missing("the catalogue that lists this file".into());
    assert_eq!(one.load(&opened, 2, &mut unpacker).err(), Some(refused.clone()));
    assert_eq!([0, 1].map(|file| one.follow(&opened, Reference { file, id: 2 }, &mut unpacker).err()), [Some(refused.clone()), Some(refused.clone())]);
    assert_eq!(one.stream(&opened, "level0", 0..1, &mut unpacker, &mut out), Err(refused));
}

#[test]
fn an_object_whose_type_tree_no_file_holds_is_refused() {
    let bytes = Serialized { trees: false, ..Serialized::hats(21) }.bytes();
    let (game, mut unpacker) = (game(&vec![("level0", bytes)]), Unpacker::default());
    let asset = game.catalogue().asset(0).expect("is listed");
    let opened = game.open(asset.file, &mut unpacker).expect("opens");
    assert_eq!((asset.name, game.load(&opened, asset.id, &mut unpacker).err()), ("", Some(Refused::NoLayoutOf("class 28".into()))));
}
