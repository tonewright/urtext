// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use urtext_unreal::animation::{At, Player};
use urtext_unreal::assets::Pose;
use urtext_unreal::{AnimSequence, Game, OnDisk, Refused, Worker};

const STILL: Pose = Pose { rotation: [0.0, 0.0, 0.0, 1.0], translation: [0.0; 3], scale: [1.0; 3] };

/// What a thread needs to play one animation after another.
#[derive(Default)]
pub struct Stage {
    worker: Worker,
    player: Player,
    pose: Vec<Pose>,
}

/// Decodes every sample of the bones and curves of the animation at `path`, and returns the size of what it made. `None`
/// if there is no animation, or one of a codec that is not read.
pub fn animation(game: &Game<OnDisk>, stage: &mut Stage, path: &str) -> Result<Option<u64>, Refused> {
    let Some(opened) = game.package(path, &mut stage.worker)? else { return Ok(None) };
    let mut loaded = opened.load()?;
    let Some(sequence) = loaded.package.find(AnimSequence::read)? else { return Ok(None) };
    let Some(clip) = loaded.streams.clip(&sequence)? else { return Ok(None) };
    stage.pose.clear();
    stage.pose.resize(sequence.bones.iter().max().map_or(0, |&last| usize::from(last) + 1), STILL);
    for sample in 0..clip.samples() {
        stage.player.pose(&clip, At::Sample(sample), &mut stage.pose);
        std::hint::black_box((&stage.pose, stage.player.curves(&clip, At::Sample(sample))));
    }
    let sample = sequence.bones.len() * size_of::<Pose>() + sequence.curves.len() * size_of::<f32>();
    Ok(Some((clip.samples() * sample) as u64))
}
