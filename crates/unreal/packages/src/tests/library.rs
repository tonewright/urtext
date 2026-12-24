// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::{Refused, ShaderLibrary};
use urtext_pak::{Extractor, Keys, Member, Pak};
use urtext_unreal_fixtures::{library, pak, File};

fn hash(n: u8) -> [u8; 20] {
    [n; 20]
}

fn shader(n: usize) -> Vec<u8> {
    (0..40 + n * 3).map(|i| (i * 7 + n) as u8).collect()
}

fn built() -> Vec<u8> {
    let shaders: Vec<(Vec<u8>, u8)> = (0..5).map(|n| (shader(n), if n % 2 == 0 { 5 } else { 0 })).collect();
    library(&[(hash(1), vec![0, 2, 4]), (hash(2), vec![3, 1])], &shaders)
}

fn fetched(library: &ShaderLibrary, mut bytes: &[u8], shaders: &[u32]) -> Vec<(u32, Vec<u8>)> {
    let mut got = Vec::new();
    library.fetch(&mut bytes, shaders, &mut |shader, code| got.push((shader, code.to_vec()))).expect("fetches");
    got
}

#[test]
fn a_library_gives_each_map_its_shaders_and_stages_and_each_shader_back_decoded_once_in_file_order() {
    let bytes = built();
    let library = ShaderLibrary::read(&mut &bytes[..]).expect("reads");
    assert_eq!((library.maps(), library.map(&hash(2)), library.map(&hash(3))), (2, Some(1), None));
    assert_eq!((library.shaders(0), library.shaders(1)), (&[0, 2, 4][..], &[3, 1][..]));
    assert_eq!((library.stage(0), library.stage(1)), (5, 0));
    assert_eq!(fetched(&library, &bytes, &[4, 1, 4, 0]), vec![(0, shader(0)), (1, shader(1)), (4, shader(4))]);
}

#[test]
fn shaders_far_apart_in_the_file_are_read_apart_and_still_come_back_whole() {
    let shaders: Vec<(Vec<u8>, u8)> = (0..3).map(|n| (vec![n as u8 + 1; 100_000 + n * 7], 5)).collect();
    let bytes = library(&[(hash(1), vec![2, 0])], &shaders);
    let library = ShaderLibrary::read(&mut &bytes[..]).expect("reads");
    assert_eq!(fetched(&library, &bytes, &[2, 0]), vec![(0, shaders[0].0.clone()), (2, shaders[2].0.clone())]);
}

#[test]
fn the_maps_whose_hash_lies_in_bytes_are_found_once_in_order_of_first_sight() {
    let bytes = built();
    let library = ShaderLibrary::read(&mut &bytes[..]).expect("reads");
    let mut near = hash(1);
    near[19] = 9;
    let text = [&[3u8, 3][..], &hash(2), &near, &hash(1), &hash(2)].concat();
    assert_eq!((library.maps_in(&text), library.maps_at(&text)), (vec![1, 0], vec![(1, 2), (0, 42)]));
    assert_eq!(library.maps_in(&[1; 19]), Vec::<usize>::new());
}

#[test]
fn two_hashes_sharing_their_first_eight_bytes_are_both_found() {
    let (a, b) = ([[1u8; 8].as_slice(), &[5; 12]].concat(), [[1u8; 8].as_slice(), &[6; 12]].concat());
    let bytes = library(&[(a.clone().try_into().unwrap(), vec![0]), (b.clone().try_into().unwrap(), vec![0])], &[(shader(0), 5)]);
    let library = ShaderLibrary::read(&mut &bytes[..]).expect("reads");
    assert_eq!((library.map(&a.clone().try_into().unwrap()), library.map(&b.clone().try_into().unwrap())), (Some(0), Some(1)));
    assert_eq!(library.maps_in(&[a, b].concat()), vec![0, 1]);
}

#[test]
fn a_library_that_states_what_it_does_not_hold_is_refused() {
    let good = built();
    let read = |bytes: &[u8]| ShaderLibrary::read(&mut &bytes[..]).err();
    let mut version = good.clone();
    version[0] = 3;
    assert_eq!(read(&version), Some(Refused::Magic));
    assert_eq!(read(&good[..good.len() / 3]), Some(Refused::Layout("a library's arrays")));
    let mut far = good.clone();
    let span = good.windows(4).position(|w| w == [3, 0, 0, 0]).expect("a span");
    far[span] = 200;
    assert_eq!(read(&far), Some(Refused::Layout("a shader map's shaders")));
    let mut spanless = good[..4 + 4 + 2 * 20 + 4 + 2 * 20].to_vec();
    spanless.extend([0; 16]);
    assert_eq!(read(&spanless), Some(Refused::Layout("a library's arrays")));
    assert_eq!(read(&good[..good.len() - 5]), Some(Refused::Layout("a shader's place")));
}

#[test]
fn a_library_in_a_compressed_pak_entry_reads_as_it_does_from_memory() {
    let bytes = built();
    let files = [File { path: "Game/Lib.ushaderbytecode", data: bytes.clone(), compressed: true, encrypted: None }];
    let built = pak(&files, false, None);
    let pak = Pak::open(&built.bytes, &Keys::default(), urtext_pak::Departures::default(), &|_: &str| true).expect("opens");
    let mut extractor = Extractor::default();
    let mut member = Member::new(&mut extractor, &pak, &built.bytes, pak.entry(0).expect("an entry"));
    let library = ShaderLibrary::read(&mut member).expect("reads");
    let mut got = Vec::new();
    library.fetch(&mut member, &[3, 2], &mut |shader, code| got.push((shader, code.to_vec()))).expect("fetches");
    assert_eq!(got, vec![(2, shader(2)), (3, shader(3))]);
}
