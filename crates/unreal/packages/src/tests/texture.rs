// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use urtext_unreal_fixtures::{bulk, formatted, header_len, named, object, package, texture, Bulk, Export, W, BULK_START};
use super::DEPARTING;
use crate::{dxgi, Departures, Package, Payloads, Place, Refused, Texture, Unprep};

fn read(exports: &[Export], departs: bool) -> (Result<Option<Texture>, Refused>, Vec<u8>) {
    let departures = if departs { &DEPARTING } else { &Departures::STOCK };
    let (uasset, uexp) = package(exports, exports.len(), if departs { 0 } else { 522 }, Some(BULK_START));
    let package = Package::read(&uasset, departures).expect("reads");
    (Texture::read(&package, &uexp), uexp)
}

#[test]
fn a_texture_finds_each_level_inline_at_its_uexp_end_in_its_ubulk_its_uptnl_or_nowhere() {
    let header = header_len(1);
    let levels = [
        (64, Bulk::Ubulk { at: 16, len: 4, fixed: true }),
        (32, Bulk::Ubulk { at: 4, len: 4, fixed: false }),
        (16, Bulk::Inline(vec![5, 6, 7])),
        (8, Bulk::AtEnd(2)),
        (4, Bulk::Optional(3)),
        (2, Bulk::Unused),
    ];
    let data = texture(false, None, &levels, false, header);
    let (texture, uexp) = read(&[Export { class: -1, outer: 0, name: "T_Skin", flags: 0, data }], false);
    let texture = texture.expect("reads").expect("a texture");
    let places: Vec<Place> = texture.levels.iter().map(|level| level.place).collect();
    assert!(matches!(places[..], [Place::Ubulk(16, 4), Place::Ubulk(4, 4), Place::Uexp(_, 3), Place::Uexp(_, 2), Place::Uptnl(_, 3), Place::Absent]));
    assert_eq!((texture.format.as_str(), texture.levels[1].width), ("PF_BC7", 32));
    let ubulk: Vec<u8> = (0..20).collect();
    let payloads = Payloads { uexp: &uexp, ubulk: Some(&ubulk), uptnl: None };
    let mut unprep = Unprep::default();
    let mut level = |n| texture.level(n, &payloads, &mut unprep).expect("in range").map(<[u8]>::to_vec);
    assert_eq!([level(0), level(1), level(2), level(3), level(4), level(5)], [Some(vec![16, 17, 18, 19]), Some(vec![4, 5, 6, 7]), Some(vec![5, 6, 7]), Some(vec![0xa7; 2]), None, None]);
}

#[test]
fn a_texture_flagged_as_keeping_no_levels_beside_no_provider_has_none() {
    let data = texture(true, Some(false), &[(64, Bulk::Unused)], false, header_len(1));
    let (texture, _) = read(&[Export { class: -1, outer: 0, name: "T_Skin", flags: 0, data }], true);
    assert_eq!(texture.expect("reads").expect("a texture").levels, []);
}

#[test]
fn a_texture_flagged_as_keeping_no_levels_takes_them_from_its_provider_rearranged_ones_put_back() {
    let header = header_len(2);
    let block: Vec<u8> = (100..116).collect();
    let mut provider = W::default();
    object(&mut provider);
    formatted(&mut provider, true, header, |w| {
        w.i32(2);
        w.u32(64).u32(64).u32(1).i32(1).i32(1).u32(0);
        for mode in 0..10 {
            w.u32((mode == 8) as u32);
        }
        bulk(w, &Bulk::Inline([&block[..], &[0x08]].concat()));
        w.u32(32).u32(32).u32(1).i32(0);
        bulk(w, &Bulk::Inline(vec![1, 2, 3]));
    });
    let data = texture(true, Some(false), &[(64, Bulk::Unused), (32, Bulk::Unused)], false, header);
    let exports = [Export { class: -1, outer: 0, name: "T_Skin", flags: 0, data }, Export { class: -2, outer: 1, name: "Provider", flags: 0, data: provider.0 }];
    let (texture, uexp) = read(&exports, true);
    let texture = texture.expect("reads").expect("a texture");
    assert_eq!((texture.levels[0].width, texture.levels[1].width, texture.levels[1].prep.is_none()), (64, 32, true));
    let payloads = Payloads { uexp: &uexp, ubulk: None, uptnl: None };
    let mut unprep = Unprep::default();
    assert_eq!(texture.level(0, &payloads, &mut unprep).expect("in range"), Some(&block[..]));
    assert_eq!(texture.level(1, &payloads, &mut unprep).expect("in range"), Some(&[1u8, 2, 3][..]));
}

#[test]
fn a_texture_whose_format_follows_with_no_flag_holds_its_own_levels() {
    let data = texture(true, None, &[(64, Bulk::Inline(vec![9; 4]))], false, header_len(1));
    let (texture, _) = read(&[Export { class: -1, outer: 0, name: "T_Skin", flags: 0, data }], true);
    assert!(matches!(texture.expect("reads").expect("a texture").levels[0].place, Place::Uexp(_, 4)));
}

#[test]
fn a_virtual_texture_or_a_format_pointing_back_is_refused_and_a_package_holding_none_reads_as_none() {
    let data = texture(false, None, &[(64, Bulk::Inline(vec![9; 4]))], true, header_len(1));
    assert_eq!(read(&[Export { class: -1, outer: 0, name: "T_Skin", flags: 0, data }], false).0, Err(Refused::Virtual));
    let mut data = texture(true, Some(true), &[(64, Bulk::Inline(vec![9; 4]))], false, header_len(1));
    let mut before = W::default();
    object(&mut before);
    let skip = before.at() as usize + 8 + 4 + 8;
    data[skip..skip + 8].copy_from_slice(&(-8i64).to_le_bytes());
    assert_eq!(read(&[Export { class: -1, outer: 0, name: "T_Skin", flags: 0, data }], true).0, Err(Refused::Layout("a format's end")));
    assert_eq!(read(&[Export { class: -2, outer: 0, name: "Provider", flags: 0, data: Vec::new() }], false).0, Ok(None));
}

#[test]
fn a_pixel_format_maps_to_the_dxgi_format_the_game_makes_it_in() {
    assert_eq!((dxgi("PF_BC7"), dxgi("PF_DXT1"), dxgi("PF_ASTC_4x4")), (Some(98), Some(71), None));
}

#[test]
fn a_texture_is_sampled_as_srgb_unless_its_srgb_setting_is_off() {
    let srgb = |setting: &str, on: bool| {
        let mut data = texture(false, None, &[(64, Bulk::Inline(vec![9; 4]))], false, header_len(1));
        data[..4].copy_from_slice(&named(setting).to_le_bytes());
        data[24] = on as u8;
        read(&[Export { class: -1, outer: 0, name: "T_Skin", flags: 0, data }], false).0.expect("reads").expect("a texture").srgb
    };
    assert_eq!((srgb("SRGB", true), srgb("SRGB", false), srgb("T_Skin", false)), (true, false, true));
}
