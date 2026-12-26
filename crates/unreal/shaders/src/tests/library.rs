// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::{ChunkId, Ranges, Refused, ShaderCode, ShaderLibrary};
use urtext_pak::{Extractor, Keys, Member, Pak};
use urtext_unreal_fixtures::{library, pak, File, Packing, Shelved};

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
    let bytes = library(&[(b.clone().try_into().unwrap(), vec![0]), (a.clone().try_into().unwrap(), vec![0])], &[(shader(0), 5)]);
    let library = ShaderLibrary::read(&mut &bytes[..]).expect("reads");
    assert_eq!((library.map(&a), library.map(&b)), (Some(1), Some(0)));
    assert_eq!(library.maps_in(&[a, b].concat()), vec![1, 0]);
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

struct Packed<'a>(Member<'a>);

impl Ranges for Packed<'_> {
    fn len(&self) -> u64 {
        self.0.len()
    }

    fn range(&mut self, from: u64, len: usize, out: &mut Vec<u8>) -> Result<(), Refused> {
        self.0.range(from, len, out)
    }
}

impl ShaderCode for Packed<'_> {
    fn group(&mut self, _: &ChunkId, _: &mut Vec<u8>) -> Result<(), Refused> {
        unreachable!("a file has none")
    }
}

#[test]
fn a_library_in_a_compressed_pak_entry_reads_as_it_does_from_memory() {
    let bytes = built();
    let files = [File { path: "Game/Lib.ushaderbytecode", data: bytes.clone(), compressed: true, encrypted: None }];
    let built = pak(&files, false, None);
    let pak = Pak::open(&built.bytes, &Keys::default(), urtext_pak::PakDepartures::STOCK, &|_: &str| true).expect("opens");
    let mut extractor = Extractor::default();
    let mut member = Packed(Member::new(&mut extractor, &pak, &built.bytes, pak.entry(0).expect("an entry")));
    let library = ShaderLibrary::read(&mut member).expect("reads");
    let mut got = Vec::new();
    library.fetch(&mut member, &[3, 2], &mut |shader, code| got.push((shader, code.to_vec()))).expect("fetches");
    assert_eq!(got, vec![(2, shader(2)), (3, shader(3))]);
}

#[derive(Clone)]
struct Chunks {
    list: Vec<u8>,
    groups: Vec<([u8; 12], Vec<u8>)>,
    read: usize,
}

impl Ranges for Chunks {
    fn len(&self) -> u64 {
        self.list.len() as u64
    }

    fn range(&mut self, from: u64, len: usize, out: &mut Vec<u8>) -> Result<(), Refused> {
        (&self.list[..]).range(from, len, out)
    }
}

impl ShaderCode for Chunks {
    fn group(&mut self, id: &ChunkId, out: &mut Vec<u8>) -> Result<(), Refused> {
        self.read += 1;
        out.clone_from(&self.groups.iter().find(|(held, _)| held[..11] == id.name).ok_or(Refused::Short)?.1);
        Ok(())
    }
}

fn shelved(width: usize, packing: Option<Packing>) -> Shelved {
    let shaders = (0..6).map(|n| (shader(n * 20), n as u8)).collect();
    Shelved { maps: vec![(vec![1; width], vec![0, 2, 4]), (vec![2; width], vec![3, 1, 0])], shaders, packing }
}

fn chunks(of: &Shelved) -> Chunks {
    let (list, groups) = of.grouped(&[vec![2, 0, 1], vec![], vec![5, 3, 4]]);
    Chunks { list, groups, read: 0 }
}

#[test]
fn a_library_of_a_container_gives_what_the_same_one_in_a_file_does_and_decodes_a_group_once() {
    for (width, packing) in [20, 8].into_iter().flat_map(|width| [None, Some(Packing::Oodle), Some(Packing::Lz4), Some(Packing::Zlib), Some(Packing::Zstd)].map(|packing| (width, packing))) {
        let of = shelved(width, packing);
        let (bytes, mut code) = (of.filed(), chunks(&of));
        let filed = ShaderLibrary::read(&mut &bytes[..]).expect("reads");
        let library = ShaderLibrary::read(&mut code).expect("reads");
        for library in [&filed, &library] {
            assert_eq!((library.maps(), library.hash(1), library.map(&vec![2; width]), library.map(&[2; 12])), (2, &vec![2; width][..], Some(1), None), "{width} {packing:?}");
            assert_eq!((library.shaders(0), library.shaders(1), (0..6).map(|n| library.stage(n)).collect::<Vec<_>>()), (&[0, 2, 4][..], &[3, 1, 0][..], vec![0, 1, 2, 3, 4, 5]));
            assert_eq!(library.maps_at(&[&[9; 3][..], &vec![2; width]].concat()), [(1, 3)]);
        }
        assert_eq!(fetched(&filed, &bytes, &[5, 0, 4]), [0, 4, 5].map(|n| (n as u32, shader(n * 20))), "{packing:?}");
        let mut got = Vec::new();
        library.fetch(&mut code, &[4, 1, 0, 5, 0], &mut |shader, code| got.push((shader, code.to_vec()))).expect("fetches");
        assert_eq!((got, code.read), ([0, 1, 5, 4].map(|n| (n as u32, shader(n * 20))).to_vec(), 2), "{width} {packing:?}");
        let mut order = vec![4, 1, 0, 5, 2, 3];
        library.order(&mut order);
        assert_eq!(order, [2, 0, 1, 5, 3, 4]);
    }
}

#[test]
fn a_group_that_lists_its_shaders_in_another_order_than_they_lie_in_gives_each_its_own() {
    let mut code = chunks(&shelved(20, None));
    let listed = code.list.len() - 6 * 4;
    code.list[listed..listed + 8].rotate_left(4);
    let (library, mut got) = (ShaderLibrary::read(&mut code).expect("reads"), Vec::new());
    library.fetch(&mut code, &[0, 1, 2], &mut |shader, code| got.push((shader, code.to_vec()))).expect("fetches");
    assert_eq!(got, [2, 0, 1].map(|n| (n as u32, shader(n * 20))));
}

#[test]
fn a_library_that_would_fit_hashes_of_twenty_bytes_and_lists_as_many_maps_as_it_hashes_only_by_eight_reads_by_eight() {
    let of = Shelved { maps: vec![(vec![2; 8], vec![0])], shaders: vec![(vec![], 5)], packing: None };
    let bytes = of.filed();
    let library = ShaderLibrary::read(&mut &bytes[..]).expect("reads");
    assert_eq!((library.maps(), library.map(&[2; 8]), library.shaders(0), library.stage(0)), (1, Some(0), &[0][..], 5));
}

#[test]
fn a_block_of_lz4_that_begins_as_another_codecs_does_reads_as_what_it_is() {
    let of = Shelved { maps: vec![], shaders: vec![([&[6][..], &[7; 7], &[7; 40]].concat(), 0)], packing: Some(Packing::Lz4) };
    let mut bytes = of.filed();
    let at = bytes.len() - Packing::Lz4.pack(&of.shaders[0].0).len();
    let block = [&[0x8c, 6][..], &[7; 7], &1u16.to_le_bytes(), &[0xf0, 9], &[7; 24]].concat();
    bytes.truncate(at);
    bytes.extend(&block);
    let packed = (block.len() as u32).to_le_bytes();
    let place = at - 4 - 4 - 9;
    bytes[place..place + 4].copy_from_slice(&packed);
    let library = ShaderLibrary::read(&mut &bytes[..]).expect("reads");
    assert_eq!(fetched(&library, &bytes, &[0]), [(0, of.shaders[0].0.clone())]);
}

#[test]
fn a_shader_said_to_hold_more_than_code_could_pack_into_it_is_refused_before_room_is_made() {
    let of = Shelved { maps: vec![], shaders: vec![(vec![0; 60_000], 0)], packing: Some(Packing::Zstd) };
    let bytes = of.filed();
    let library = ShaderLibrary::read(&mut &bytes[..]).expect("reads");
    assert_eq!(library.fetch(&mut &bytes[..], &[0], &mut |_, _| ()), Err(Refused::Layout("a shader's size")));
}

#[test]
fn hashes_a_file_chose_to_lie_together_are_all_found_and_none_beside_them() {
    let maps: Vec<_> = (0..20_000u64).map(|n| ([(n << 30).to_le_bytes(), [0; 8]].concat()[..8].to_vec(), vec![])).collect();
    let bytes = Shelved { maps: maps.clone(), shaders: vec![], packing: None }.filed();
    let library = ShaderLibrary::read(&mut &bytes[..]).expect("reads");
    assert!(maps.iter().enumerate().all(|(n, (hash, _))| library.map(hash) == Some(n)));
    assert!([1u64, (20_000 << 30), u64::MAX].iter().all(|n| library.map(&n.to_le_bytes()).is_none()));
}

#[test]
fn a_library_of_a_container_that_is_cut_or_groups_its_shaders_otherwise_than_it_places_them_is_refused() {
    let good = chunks(&shelved(20, None));
    for len in 0..good.list.len() {
        assert!(ShaderLibrary::read(&mut Chunks { list: good.list[..len].to_vec(), ..good.clone() }).is_err(), "at {len}");
    }
    let misplaced = Refused::Layout("a group's shaders");
    let of = shelved(20, None);
    let spoilt = |groups: &[Vec<u32>], spoil: &dyn Fn(&mut Vec<u8>)| {
        let (mut list, groups) = of.grouped(groups);
        spoil(&mut list);
        ShaderLibrary::read(&mut Chunks { list, groups, read: 0 }).err()
    };
    let whole = [vec![2, 0, 1], vec![5, 3, 4]];
    assert_eq!(spoilt(&whole, &|_| ()), None);
    assert_eq!(spoilt(&whole, &|list| list.push(0)), Some(Refused::Layout("a library's arrays")), "more after its arrays");
    assert_eq!(spoilt(&[vec![2, 0, 1], vec![5, 3]], &|_| ()), Some(misplaced.clone()), "a shader in no group");
    assert_eq!(spoilt(&[vec![2, 0, 1], vec![5, 3, 4, 2], vec![2]], &|_| ()), Some(misplaced.clone()), "one in a group that is not its own");
    assert_eq!(spoilt(&[vec![2, 0, 1], vec![5, 3, 4, 4]], &|_| ()), Some(misplaced.clone()), "one listed twice");
    let empty = Shelved { shaders: vec![(vec![], 0), (vec![1; 9], 0)], ..shelved(20, None) }.grouped(&[vec![0, 1]]).0;
    assert_eq!(ShaderLibrary::read(&mut &empty[..]).err(), Some(misplaced.clone()), "one that begins where the next does");
    let place = |list: &[u8]| list.len() - 4 * 12 - 4 - 2 * 16 - 4 - 8 * 6;
    assert_eq!(spoilt(&whole, &|list| { let at = place(list) + 2 * 8; list[at + 4] |= 4 }), Some(misplaced.clone()), "bytes before the first");
    // Its last arrays, from the end: twelve numbers, how many, two groups.
    let groups = |list: &[u8]| list.len() - 4 * 12 - 4 - 2 * 16;
    assert_eq!(spoilt(&whole, &|list| { let at = groups(list); list[at + 4] = 200 }), Some(misplaced.clone()), "more shaders than are listed");
    assert_eq!(spoilt(&whole, &|list| { let at = groups(list); list[at + 8..at + 12].fill(0) }), Some(misplaced), "a group shorter than its shaders");
    let kind = |list: &mut Vec<u8>| { let at = list.windows(12).position(|name| name == [[1; 11].as_slice(), &[9]].concat()).expect("a chunk's name"); list[at + 11] = 2 };
    assert_eq!(spoilt(&whole, &kind), Some(Refused::Layout("the chunk of a group of shaders")));
    let (library, mut short) = (ShaderLibrary::read(&mut good.clone()).expect("reads"), good.clone());
    short.groups[0].1.pop();
    assert_eq!(library.fetch(&mut short, &[0], &mut |_, _| ()), Err(Refused::Short));
    assert_eq!(library.fetch(&mut &good.list[..], &[0], &mut |_, _| ()), Err(Refused::unsupported("a group of shaders, which its container alone holds")));
}
