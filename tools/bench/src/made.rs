// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::hint::black_box;
use std::time::Instant;

use bc7prep::{Decoder, Header as Rearranged, MODES};
use crunch_fixtures::Packed;
use urtext_packages::{Departures, Header, Package, Texture};
use urtext_pak::{All, Extractor, Keys, Pak};
use urtext_unreal_fixtures::{header_len, package, pak, texture, Bulk, Export, File, KEY};

const PASSES: usize = 15;
const FILES: usize = 50_000;
const LARGE: usize = 8 << 20;
const PACKAGES: usize = 1_000;

// Kraken's decoder is left out, as nothing here compresses with it.
pub fn measure() {
    println!("Files made in memory, one thread, the median of {PASSES} passes. Kraken is only measured with a folder of paks.\n");
    let paths = (0..FILES).map(|n| File { path: Box::leak(format!("Game/Made/F{:03}/T_{n}.uasset", n % 500).into_boxed_str()), data: vec![0; 16], compressed: false, encrypted: None });
    let index = pak(&paths.collect::<Vec<File>>(), false, Some(&KEY)).bytes;
    let keys: Keys = [KEY].into_iter().collect();
    row(&format!("open an encrypted pak of {FILES} files"), || Pak::open(&index, &keys, urtext_pak::PakDepartures::STOCK, &All).expect("opens").paths().count());

    let sealed = pak(&[File { path: "Game/large.ubulk", data: noise(LARGE), compressed: false, encrypted: Some(0) }], false, Some(&KEY)).bytes;
    let (held, mut extractor, mut out) = (Pak::open(&sealed, &keys, urtext_pak::PakDepartures::STOCK, &All).expect("opens"), Extractor::default(), Vec::new());
    let entry = held.entry(0).expect("an entry");
    rate("read an encrypted file", LARGE, || extractor.read(&held, &sealed, &entry, &mut out).expect("reads"));

    let (header, payload) = rearranged();
    let (mut decoder, mut blocks) = (Decoder::default(), Vec::new());
    rate("undo BC7Prep on a mip", header.blocks() * 16, || decoder.decode(&header, &payload, &mut blocks).expect("decodes"));

    let packed = Packed::patterned(2048, 2048, true, 1).bytes();
    rate("unpack a texture packed by Crunch", 2048 * 2048, || crunch::Texture::open(&packed).expect("opens").level(0, &mut blocks).expect("is there").expect("unpacks"));

    let data = texture(false, None, &[(64, Bulk::Inline(vec![0; 4096]))], false, header_len(1));
    let (uasset, uexp) = package(&[Export { class: -1, outer: 0, name: "T_Skin", flags: 0, data }], 1, 522, None);
    row(&format!("read {PACKAGES} packages and their texture's levels"), || {
        for _ in 0..PACKAGES {
            let package = Package::new(Header::read(&uasset, &Departures::STOCK).expect("reads"), &uexp);
            black_box(package.find(Texture::read).expect("reads"));
        }
    });
}

fn rearranged() -> (Rearranged, Vec<u8>) {
    let blocks = LARGE / 16;
    let mut modes = [0u32; MODES];
    let order: Vec<usize> = (0..blocks).map(|block| [6, 6, 1, 3, 6, 7, 6, 0][block / 4 % 8]).collect();
    order.iter().for_each(|&mode| modes[mode] += 1);
    let mut payload = noise(blocks * 16);
    payload.extend(order.chunks(2).map(|pair| pair[0] as u8 | (pair[1] as u8) << 4));
    (Rearranged { modes, flags: 0xff }, payload)
}

fn noise(len: usize) -> Vec<u8> {
    let mut state = 0x9e37_79b9_7f4a_7c15u64;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    (0..len.div_ceil(8)).flat_map(|_| next().to_le_bytes()).take(len).collect()
}

fn median<T>(mut work: impl FnMut() -> T) -> f64 {
    let mut times: Vec<f64> = (0..PASSES)
        .map(|_| {
            let from = Instant::now();
            black_box(work());
            from.elapsed().as_secs_f64() * 1e3
        })
        .collect();
    times.sort_by(f64::total_cmp);
    times[PASSES / 2]
}

fn row<T>(work: &str, does: impl FnMut() -> T) {
    println!("{work:<52} {:>8.2} ms", median(does));
}

fn rate<T>(work: &str, bytes: usize, does: impl FnMut() -> T) {
    println!("{work:<52} {:>8.2} GB/s", bytes as f64 / 1e6 / median(does));
}
