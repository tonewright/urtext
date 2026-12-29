// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use urtext_cursor::Refused;
use urtext_fixtures::{clip, clip_apart};

use crate::{At, Packed, Player, Split};

#[test]
fn a_sample_has_the_values_that_acl_gives_at_its_time() {
    let (clip, decoded) = clip("one float");
    let (packed, mut player) = (Packed::read(&[], clip.floats, None).expect("reads"), Player::default());
    let whole: Vec<_> = decoded.iter().filter(|want| (0.0..=packed.duration()).contains(&want[0]) && (want[0] * packed.sample_rate()).fract() == 0.0).collect();
    assert!(whole.len() > 1);
    for want in whole {
        assert_eq!(player.values(&packed, At::Sample((want[0] * packed.sample_rate()) as usize)), &want[1..], "at {}", want[0]);
    }
}

#[test]
fn samples_kept_apart_are_read_by_their_database() {
    let ((clip, whole), mut player) = (clip_apart(), Player::default());
    let packed = Packed::read(clip.transforms, &[], Some(Split { database: clip.database, samples: clip.bulk })).expect("reads");
    for want in whole {
        let made: Vec<f32> = player.transforms(&packed, At::Seconds(want[0])).iter().flat_map(|of| [&of.rotation[..], &of.translation, &of.scale].concat()).collect();
        assert_eq!(made, want[1..=made.len()], "{} at {}", clip.name, want[0]);
    }
    let without = Packed::read(clip.transforms, &[], None).map(|_| ());
    assert_eq!(without, Err(Refused::unsupported("an animation that lacks the database of its samples")));
}

#[test]
fn a_clip_of_more_samples_than_an_animation_has_is_refused_though_none_is_stored() {
    let mut bytes = clip("one segment").0.transforms.to_vec();
    // No tracks, and as many samples as the header can state.
    bytes[16..20].fill(0);
    bytes[20..24].fill(0xFF);
    assert_eq!(Packed::read(&bytes, &[], None).map(|_| ()), Err(Refused::Malformed("an animation's samples")));
}
