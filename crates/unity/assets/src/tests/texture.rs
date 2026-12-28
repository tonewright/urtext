// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crunch_fixtures::Packed;
use urtext_cursor::Refused;
use urtext_unity_fixtures::MadeTexture;

use super::with;
use crate::{Data, Level, PixelFormat, Texture};

const NOTHING: [&str; 2] = ["Texture2D", "Texture2D"];

fn read<R>(made: &MadeTexture, changed: [&str; 2], read: impl FnOnce(Result<Option<Texture>, Refused>) -> R) -> R {
    with(Texture::CLASSES[0], &made.bytes(), changed, |object| read(Texture::read(object)))
}

fn refused(made: &MadeTexture) -> Refused {
    read(made, NOTHING, |texture| texture.expect_err("is refused"))
}

// The size and the bytes of each level.
fn levels(made: &MadeTexture) -> Result<Vec<(u32, u32, Vec<u8>)>, Refused> {
    read(made, NOTHING, |texture| {
        let texture = texture?.expect("is a texture");
        let Data::Held(bytes) = texture.data else { panic!("the pixels lie elsewhere") };
        let (pixels, mut out, mut all) = (texture.pixels(bytes)?, Vec::new(), Vec::new());
        while let Some(Level { width, height, bytes }) = pixels.level(all.len() as u32, &mut out)? {
            all.push((width, height, bytes.to_vec()));
        }
        assert!((0..=texture.level_count).map(|n| texture.level_size(n)).eq(all.iter().map(|level| Some((level.0, level.1))).chain([None])));
        assert_eq!((pixels.level_count(), pixels.format()), (texture.level_count, texture.format));
        Ok(all)
    })
}

#[test]
fn the_levels_of_a_texture_lie_one_after_another() {
    let data: Vec<u8> = (0..60).collect();
    let pixels = MadeTexture { size: (4, 2), format: 3, levels: 3, data: data.clone(), space: 1, ..MadeTexture::default() };
    assert_eq!(levels(&pixels), Ok(vec![(4, 2, data[..24].to_vec()), (2, 1, data[24..30].to_vec()), (1, 1, data[30..33].to_vec())]));
    read(&pixels, NOTHING, |texture| {
        let texture = texture.expect("reads").expect("is a texture");
        assert_eq!((texture.name, texture.width, texture.height, texture.format, texture.srgb), ("Felt", 4, 2, PixelFormat::Rgb8, true));
    });
    // Blocks of four by four, of which the last in a row or column may be cut.
    let blocks = MadeTexture { size: (5, 8), format: 10, levels: 3, ..pixels };
    assert_eq!(levels(&blocks), Ok(vec![(5, 8, data[..32].to_vec()), (2, 4, data[32..40].to_vec()), (1, 2, data[40..48].to_vec())]));
    assert_eq!(levels(&MadeTexture { data: data[..47].to_vec(), ..blocks }), Err(Refused::Malformed("image data")));
}

#[test]
fn a_texture_that_crunch_packed_is_unpacked() {
    for (alpha, format) in [(false, 28), (true, 29)] {
        let packed = Packed::patterned(20, 12, alpha, 3);
        let made = MadeTexture { size: (20, 12), format, levels: 3, data: packed.bytes(), ..MadeTexture::default() };
        let sizes = [(20, 12), (10, 6), (5, 3)];
        assert_eq!(levels(&made), Ok(sizes.iter().zip(packed.levels).map(|(&(width, height), level)| (width, height, level)).collect()));
        // It must be what the texture says it is.
        let head = Err(Refused::Malformed("the head of a texture packed by Crunch"));
        for other in [MadeTexture { size: (20, 11), ..made.clone() }, MadeTexture { size: (19, 12), ..made.clone() }, MadeTexture { levels: 2, ..made.clone() }, MadeTexture { format: 57 - format, ..made.clone() }] {
            assert_eq!(levels(&other), head);
        }
        assert_eq!(levels(&MadeTexture { data: vec![0; 90], ..made.clone() }), Err(Refused::Malformed("a texture packed by Crunch")));
        let mut unknown = made.clone();
        unknown.data[18] = 10;
        assert_eq!(levels(&unknown), Err(Refused::Unsupported("Crunch's format 10 is not supported".into())));
    }
}

#[test]
fn every_format_is_known_by_its_number() {
    use PixelFormat::*;
    let pixels = [(1, A8, 1), (2, Bgra4, 2), (3, Rgb8, 3), (4, Rgba8, 4), (5, Argb8, 4), (7, B5g6r5, 2), (9, R16, 2), (13, Abgr4, 2), (14, Bgra8, 4), (15, R16Float, 2), (16, Rg16Float, 4), (17, Rgba16Float, 8), (18, R32Float, 4), (19, Rg32Float, 8), (20, Rgba32Float, 16), (22, Rgb9e5, 4), (62, Rg8, 2), (63, R8, 1), (72, Rg16, 4), (73, Rgb16, 6), (74, Rgba16, 8)];
    let blocks = [(10, Bc1, 8), (12, Bc3, 16), (24, Bc6h, 16), (25, Bc7, 16), (26, Bc4, 8), (27, Bc5, 16)];
    for ((number, format, size), side) in pixels.map(|pixel| (pixel, 1)).into_iter().chain(blocks.map(|block| (block, 4))) {
        let made = |size| MadeTexture { size: (side, 2 * side), format: number, data: vec![1; size], ..MadeTexture::default() };
        assert_eq!(read(&made(2 * size), NOTHING, |texture| texture.expect("reads").expect("is a texture").format), format);
        assert_eq!(levels(&made(2 * size)).map(|levels| levels[0].2.len()), Ok(2 * size), "{format:?}");
        assert!(levels(&made(2 * size - 1)).is_err(), "{format:?}");
    }
    assert_eq!(refused(&MadeTexture { format: 34, ..MadeTexture::default() }), Refused::Unsupported("a texture of format 34".into()));
}

#[test]
fn a_texture_states_no_more_levels_than_its_size_has() {
    let made = |size, levels, images| MadeTexture { size, levels, images, data: vec![0; 64], ..MadeTexture::default() };
    for size in [(1, 4), (4, 1)] {
        assert_eq!(levels(&made(size, 3, 1)).map(|levels| levels.len()), Ok(3));
    }
    for (size, levels) in [((2, 4), 4), ((0, 4), 1), ((4, 0), 1), ((0, 0), 1), ((1, 1), u32::MAX >> 1)] {
        assert_eq!(refused(&made(size, levels, 1)), Refused::Malformed("m_MipCount"), "{size:?}");
    }
    for format in [4, 28] {
        let filled = MadeTexture { format, data: vec![], ..made((8, 8), 4, 0) };
        assert_eq!(levels(&filled), Ok(vec![]), "one that is filled while the game runs");
    }
    assert_eq!(refused(&made((1, 1), 1, 2)), Refused::unsupported("a texture of more than one image"));
    // More bytes than an address can state.
    assert_eq!(levels(&MadeTexture { format: 20, ..made((i32::MAX as u32, i32::MAX as u32), 1, 1) }), Err(Refused::Malformed("image data")));
}

#[test]
fn the_largest_levels_can_be_left_out() {
    let plain = MadeTexture { size: (4, 2), format: 3, levels: 3, data: (0..40).collect(), ..MadeTexture::default() };
    let packed = MadeTexture { size: (20, 12), format: 28, levels: 3, data: Packed::patterned(20, 12, false, 3).bytes(), ..MadeTexture::default() };
    for (made, starts) in [(plain, [0, 24, 30, 33]), (packed, [0; 4])] {
        let all = levels(&made).expect("reads");
        read(&made, NOTHING, |texture| {
            let texture = texture.expect("reads").expect("is a texture");
            assert_eq!(texture.is_packed(), made.format == 28);
            for (n, start) in starts.into_iter().enumerate() {
                let small = texture.clone().without_largest(n as u32).expect("holds them");
                // One by one is the same.
                let steps = (0..n).try_fold(texture.clone(), |texture, _| texture.without_largest(1));
                assert_eq!(steps.as_ref(), Ok(&small));
                assert_eq!((small.data.clone(), small.level_count), (Data::Held(&made.data[start..]), 3 - n as u32));
                let (pixels, mut out) = (small.pixels(&made.data[start..]).expect("holds them"), Vec::new());
                for (at, (width, height, bytes)) in all[n..].iter().enumerate() {
                    assert_eq!(small.level_size(at as u32), Some((*width, *height)));
                    assert_eq!(pixels.level(at as u32, &mut out), Ok(Some(Level { width: *width, height: *height, bytes })), "{n} {at}");
                }
            }
            assert_eq!(texture.clone().without_largest(9), texture.clone().without_largest(3));
            let streamed = |end| {
                let mut texture = texture.clone();
                texture.data = Data::Streamed { path: "a", range: 100..end };
                texture.without_largest(1)
            };
            assert_eq!(streamed(200).map(|small| small.data), Ok(Data::Streamed { path: "a", range: 100 + starts[1] as u64..200 }));
            assert_eq!(streamed(110).err(), (!texture.is_packed()).then_some(Refused::Malformed("image data")));
        });
    }
}

#[test]
fn what_would_be_guessed_is_refused() {
    assert_eq!(refused(&MadeTexture { space: 2, data: vec![0; 4], ..MadeTexture::default() }), Refused::Malformed("m_ColorSpace"));
    let console = MadeTexture { console: vec![0], data: vec![0; 4], ..MadeTexture::default() };
    assert_eq!(refused(&console), Refused::unsupported("a texture laid out for a console"));
    // Engines before Unity 2020 lack the field.
    assert!(read(&console, ["m_PlatformBlob", "m_Other"], |texture| texture.is_ok()));
}
