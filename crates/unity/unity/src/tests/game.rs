// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use urtext_unity_fixtures::{scrambled, tables, Archive, Serialized, Recorded};

use crate::{Asset, Game, Indexer, Page, Reference, Refused, ScrambleTables, Trees, Value, Wanted, Worker};

type Files = Vec<(&'static str, Vec<u8>)>;

fn indexer() -> Indexer {
    Indexer::new(Wanted::new([28])).with_tables(ScrambleTables::new(&tables()).expect("are tables"))
}

fn game(files: &Files) -> Game<Vec<u8>> {
    let (indexer, mut worker) = (indexer(), Worker::default());
    let pages = files.iter().map(|(name, bytes)| (bytes.clone(), indexer.page(name, bytes, &mut worker).expect("reads"))).collect();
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
        let mut worker = Worker::default();
        for asset in game.catalogue().assets() {
            let opened = game.open(asset.file, &mut worker).expect("opens");
            let loaded = game.load(&opened, asset.id, &mut worker).expect("reads");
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
    let (game, mut worker) = (game(&files), Worker::default());
    let coat = game.open(named(&game, "Coat").file, &mut worker).expect("opens");
    let mut follow = |file, id| game.follow(&coat, Reference { file, id }, &mut worker).map(|to| (to.file.id(), to.id, to.copies));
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
    let (game, mut worker, mut out) = (game(&files), Worker::default(), Vec::new());
    for (name, data) in [("Cap", 3), ("Bowler", 4)] {
        let opened = game.open(named(&game, name).file, &mut worker).expect("opens");
        game.stream(&opened, "archive:/CAB-1/CAB-1.resS", 10..25, &mut worker, &mut out).expect("reads");
        assert_eq!(out, [data; 15]);
        assert_eq!(game.stream(&opened, "CAB-1.resS", 10..31, &mut worker, &mut out), Err(Refused::Short));
        assert_eq!(game.stream(&opened, "CAB-5.resS", 0..1, &mut worker, &mut out), Err(Refused::Missing("CAB-5.resS".into())));
    }
}

#[test]
fn a_file_that_changed_since_it_was_indexed_is_refused() {
    let (indexer, bytes) = (indexer(), file(1, "Cap", vec![]));
    let page = indexer.page("level0", &bytes, &mut Worker::default()).expect("reads");
    assert!(indexer.is_current(&page));
    assert_eq!(indexer.game(vec![(&bytes[1..], page)]).err(), Some(Refused::Malformed("the size of a file since it was indexed")));
    let [before, after] = ["CAB-1", "CAB-2"].map(|name| archive(vec![(name, file(1, "Cap", vec![]))]));
    let indexer = self::indexer();
    let page = indexer.page("a.blk", &before, &mut Worker::default()).expect("reads");
    let game = indexer.game(vec![(after, page)]).expect("is of the same size");
    let cap = game.catalogue().asset(0).expect("is listed").file;
    assert_eq!(game.open(cap, &mut Worker::default()).err(), Some(Refused::Malformed("an archive since it was indexed")));
}

#[test]
fn the_other_files_of_a_name_are_opened_only_if_they_are_needed() {
    let damaged = |id, name| [archive(vec![("CAB-2", file(id, name, vec![]))]), archive(vec![("pad.bin", vec![0; 90])])].concat();
    let whole = archive(vec![("CAB-1", file(1, "Coat", vec!["CAB-2", "CAB-3"])), ("CAB-2", file(5, "Near", vec![]))]);
    let mut files = vec![("a.blk", damaged(6, "Old")), ("b.blk", whole)];
    files.extend((0..70).map(|_| ("c.blk", archive(vec![("CAB-3", file(5, "Many", vec![])), ("CAB-2", file(7, "Late", vec![]))]))));
    let (indexer, mut worker) = (indexer(), Worker::default());
    let mut pages: Vec<_> = files.iter().map(|(name, bytes)| (bytes.clone(), indexer.page(name, bytes, &mut worker).expect("reads"))).collect();
    pages[0].0[..200].fill(0);
    let game = indexer.game(pages).expect("fits");
    let coat = game.open(game.catalogue().assets().find(|asset| asset.name == "Coat").expect("is listed").file, &mut worker).expect("opens");
    let mut follow = |file, id| game.follow(&coat, Reference { file, id }, &mut worker).map(|to| (to.file.name().to_string(), to.id, to.copies));
    assert_eq!(follow(1, 5), Ok(("CAB-2".into(), 5, 72)));
    assert_eq!(follow(1, 7), Ok(("CAB-2".into(), 7, 72)));
    assert!(matches!(follow(2, 6), Err(Refused::Unsupported(_))));
}

#[test]
fn what_another_game_opened_is_refused() {
    let one = game(&vec![("level0", file(1, "Cap", vec![]))]);
    let two = game(&vec![("level0", file(1, "Cap", vec![])), ("level1", file(2, "Bowler", vec!["level0"]))]);
    let (mut worker, mut out) = (Worker::default(), Vec::new());
    let opened = two.open(named(&two, "Bowler").file, &mut worker).expect("opens");
    let refused = Refused::Missing("the game that opened this file".into());
    assert_eq!(one.load(&opened, 2, &mut worker).err(), Some(refused.clone()));
    assert_eq!([0, 1].map(|file| one.follow(&opened, Reference { file, id: 2 }, &mut worker).err()), [Some(refused.clone()), Some(refused.clone())]);
    assert_eq!(one.stream(&opened, "level0", 0..1, &mut worker, &mut out), Err(refused));
    assert_eq!(one.open(opened.id(), &mut worker).err(), Some(Refused::Missing("the catalogue that lists this file".into())));
}

#[test]
fn an_update_that_lists_the_same_assets_is_read_again() {
    let of = |to| game(&vec![("level0", file(1, "Coat", vec![to])), ("CAB-2", file(5, "Cap", vec![])), ("CAB-3", file(5, "Top", vec![]))]);
    let (before, after, mut worker) = (of("CAB-2"), of("CAB-3"), Worker::default());
    let coat = before.catalogue().asset(0).expect("is listed").file;
    assert_eq!(Some(coat), after.catalogue().asset(0).map(|asset| asset.file));
    let old = before.open(coat, &mut worker).expect("opens");
    let new = after.open(coat, &mut worker).expect("opens");
    let cap = Reference { file: 1, id: 5 };
    assert_eq!(after.follow(&new, cap, &mut worker).expect("is there").file.name(), "CAB-3");
    assert!(after.follow(&old, cap, &mut worker).is_err());
}

#[test]
fn an_object_whose_type_tree_no_file_holds_is_refused() {
    let bytes = Serialized { trees: false, ..Serialized::hats(21) }.bytes();
    let (game, mut worker) = (game(&vec![("level0", bytes)]), Worker::default());
    let asset = game.catalogue().asset(0).expect("is listed");
    let opened = game.open(asset.file, &mut worker).expect("opens");
    assert_eq!((asset.name, game.load(&opened, asset.id, &mut worker).err()), ("", Some(Refused::NoLayoutOf(format!("class 28 {}", "01".repeat(16))))));
}

fn counted(files: &Files) -> Vec<Recorded<&[u8]>> {
    files.iter().map(|(_, bytes)| Recorded::new(&bytes[..])).collect()
}

fn over<'s>(files: &Files, sources: &'s [Recorded<&'s [u8]>]) -> Game<&'s Recorded<&'s [u8]>> {
    let (indexer, mut worker) = (indexer(), Worker::default());
    let pages = files.iter().zip(sources).map(|((name, bytes), source)| (source, indexer.page(name, bytes, &mut worker).expect("reads"))).collect();
    indexer.game(pages).expect("fits")
}

fn reads(sources: &[Recorded<&[u8]>]) -> Vec<usize> {
    sources.iter().map(|source| source.reads().len()).collect()
}

#[test]
fn what_many_references_lead_to_is_read_once() {
    let files = vec![("a.blk", archive(vec![("CAB-1", file(1, "Coat", vec!["CAB-2"]))])), ("b.blk", archive(vec![("CAB-2", file(5, "Cap", vec![])), ("CAB-2.resS", vec![3; 90])]))];
    let sources = counted(&files);
    let game = over(&files, &sources);
    let coat = game.catalogue().asset(0).expect("is listed").file;
    let (mut worker, mut out) = (Worker::default(), Vec::new());
    let mut after = |times: u64| {
        for n in 0..times {
            let coat = game.open(coat, &mut worker).expect("opens");
            game.follow(&coat, Reference { file: 1, id: 5 }, &mut worker).expect("is there");
            game.stream(&coat, "CAB-2.resS", n..n + 9, &mut worker, &mut out).expect("reads");
        }
        reads(&sources)
    };
    let once = after(1);
    assert!(once.iter().all(|&reads| reads > 0));
    assert_eq!(after(50), once);
}

#[test]
fn an_archive_is_opened_once_for_all_of_its_files() {
    let opened = |names: &[&'static str]| {
        let files = vec![("a.blk", archive(names.iter().map(|&name| (name, file(1, "Cap", vec![]))).collect()))];
        let sources = counted(&files);
        let (game, mut worker) = (over(&files, &sources), Worker::default());
        for asset in game.catalogue().assets() {
            let file = game.open(asset.file, &mut worker).expect("opens");
            game.load(&file, asset.id, &mut worker).expect("reads");
        }
        reads(&sources)
    };
    let names = ["A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "N", "O", "P", "Q", "R", "S", "T"];
    assert_eq!(opened(&names), opened(&names[..2]));
}

#[test]
fn a_worker_keeps_the_last_files_it_used_and_no_more() {
    let files = (0..17).map(|_| ("level0", file(1, "Cap", vec![]))).collect();
    let sources = counted(&files);
    let game = over(&files, &sources);
    let files: Vec<_> = game.catalogue().assets().map(|asset| asset.file).collect();
    let mut worker = Worker::default();
    let mut open = |n: usize| {
        game.open(files[n], &mut worker).expect("opens");
        reads(&sources)[n]
    };
    let (first, second) = (open(0), open(1));
    for n in 2..17 {
        open(n);
        assert_eq!(open(0), first);
    }
    assert!(open(1) > second);
}
