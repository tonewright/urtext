// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::sync::LazyLock;

use urtext_sealed::sealed;
use urtext_unity::files::{archives, Archive, Ranges, SerializedFile, Unpacker};
use urtext_unity::assets::{Attribute, Data, Pose};
use urtext_unity::animation::{At, Player};
use urtext_unity::{AnimationClip, Hash128, Indexer, Kind, Material, Mesh, Page, ReadAt, Refused, Rig, ScrambleTables, Shader, SkinnedRenderer, Struct, Texture, Trees, Value, Wanted, Worker};
use urtext_unity_fixtures::{clip_layout, tables, MODEL};

const MOST: u64 = 1 << 20;

/// Runs the reader of Unity's archives, and reads every small file in one. Its halves must make up the whole.
pub fn archive(input: &[u8]) -> bool {
    indexed("a.bundle", input, &indexer());
    read(input, None)
}

/// Runs the reader of scrambled archives in the same way, with the tables that the seeds are scrambled by.
pub fn scrambled(input: &[u8]) -> bool {
    static TABLES: LazyLock<ScrambleTables> = LazyLock::new(|| ScrambleTables::new(&tables()).expect("are tables"));
    indexed("a.blk", input, &indexer().with_tables(TABLES.clone()));
    read(input, Some(&TABLES))
}

pub(crate) fn indexer() -> Indexer {
    Indexer::new(Wanted::new([28, 114]).with_paths())
}

// Indexes the file, whose page must be one that can be saved, and opens every asset in it.
fn indexed(name: &str, input: &[u8], indexer: &Indexer) {
    let mut worker = Worker::default();
    let page = match indexer.page(name, &input, &mut worker) {
        Err(why) => return assert_ne!(why, Refused::Malformed("a saved page")),
        Ok(page) => page,
    };
    let game = self::indexer().game(vec![(input, page)]).expect("is of its size");
    for asset in game.catalogue().assets().take(8) {
        _ = game.open(asset.file, &mut worker).and_then(|file| game.load(&file, asset.id, &mut worker));
    }
}

/// Runs the reader of saved pages over a page whose checksum is made to fit, and looks up everything in it.
pub fn page(input: &[u8]) -> bool {
    let Some(input) = resealed(input) else { return false };
    let Ok(page) = Page::saved(input) else { return false };
    let mut worker = Worker::default();
    let len = page.source_len();
    let game = indexer().game(vec![(Empty(len), page)]).expect("is of its size");
    for (n, asset) in game.catalogue().assets().enumerate() {
        assert_eq!(game.catalogue().asset(n), Some(asset));
        assert!(game.open(asset.file, &mut worker).is_err());
    }
    game.catalogue().unread().for_each(|file| assert!(game.open(file, &mut worker).is_err()));
    true
}

/// Runs the reader of saved type trees over some whose checksum is made to fit. They must be the same when saved again.
pub fn trees(input: &[u8]) -> bool {
    let Some(input) = resealed(input) else { return false };
    let Ok(trees) = Trees::saved(&input) else { return false };
    let again = Trees::saved(&trees.bytes()).expect("reads what it wrote");
    assert!(again.bytes() == trees.bytes());
    true
}

// The tree of `kind`, if a text can state it, must be the same when it is written and read again.
fn restated(trees: &Trees, kind: &Kind) -> bool {
    let (Some(tree), Some(written)) = (trees.get(kind), trees.layout(kind)) else { return false };
    let again = Trees::default();
    again.supply(&written).expect("reads what it wrote");
    assert!(again.get(kind).is_some_and(|again| again.hash() == tree.hash()));
    assert_eq!(again.layout(kind), Some(written));
    true
}

/// Runs the reader of supplied layouts over a text. Each must be the same when it is written and read again.
pub fn layouts(input: &[u8]) -> bool {
    let (Ok(text), trees) = (std::str::from_utf8(input), Trees::default()) else { return false };
    let Ok(supplied) = trees.supply(text) else { return false };
    supplied.iter().for_each(|layout| assert!(restated(&trees, &layout.kind)));
    true
}

/// Reads the skeleton of every skinned renderer in a serialized file of a scene or in an archive, and finds its bones again by their paths.
pub fn skeleton(input: &[u8]) -> bool {
    let trees = Trees::default();
    trees.supply(MODEL).expect("are layouts");
    let (indexer, mut worker) = (Indexer::new(Wanted::new(SkinnedRenderer::CLASSES.iter().copied())).with_trees(trees), Worker::default());
    let Ok(page) = indexer.page("level0", &input, &mut worker) else { return false };
    let game = indexer.game(vec![(input, page)]).expect("is of its size");
    let mut read = false;
    for asset in game.catalogue().assets().take(8) {
        let Ok(file) = game.open(asset.file, &mut worker) else { continue };
        let Ok(loaded) = game.load(&file, asset.id, &mut worker) else { continue };
        let Some(renderer) = loaded.fields().ok().and_then(|object| SkinnedRenderer::read(&object).ok()?) else { continue };
        let Ok(Rig { skeleton, joints, .. }) = game.skeleton(&file, &renderer.bones, &mut worker) else { continue };
        assert_eq!(joints.len(), renderer.bones.len());
        assert!(skeleton.joints().iter().enumerate().all(|(n, joint)| joint.parent.is_none_or(|parent| (parent as usize) < n)));
        assert_eq!(skeleton.joints_of(&[0, 1, 0xdead]).len(), 3);
        read = true;
    }
    read
}

/// Runs the readers of a mesh, an animation clip, a texture, a material, a shader and a skinned renderer over an object's bytes, and reads everything in what they give.
pub fn model(input: &[u8]) -> bool {
    static TREES: LazyLock<Trees> = LazyLock::new(|| {
        let trees = Trees::default();
        trees.supply(MODEL).and_then(|_| trees.supply(&clip_layout(false))).expect("are layouts");
        trees
    });
    let Some((&class, bytes)) = input.split_first() else { return false };
    let Some(tree) = TREES.get(&Kind::new(class.into(), Hash128([class; 16]))) else { return false };
    let Ok(object) = tree.object(bytes) else { return false };
    if let Ok(Some(clip)) = AnimationClip::read(&object) {
        return played(&clip, bytes);
    }
    if let Ok(Some(mut texture)) = Texture::read(&object) {
        // Pixels of another file are taken from the object, which has to hold them all from here on.
        let held = if let Data::Held(held) = texture.data { held } else { bytes };
        texture.data = Data::Held(held);
        let (Ok(pixels), mut out, mut other) = (texture.pixels(held), Vec::new(), Vec::new()) else { return false };
        let last = texture.level_count.saturating_sub(1);
        let small = texture.clone().without_largest(last).expect("holds all levels");
        let start = if texture.is_packed() { 0 } else { held.len() - if let Data::Held(rest) = small.data { rest.len() } else { held.len() } };
        let small = small.pixels(&held[start..]).expect("holds all levels");
        assert_eq!((pixels.level_count(), pixels.level(texture.level_count, &mut out)), (texture.level_count, Ok(None)));
        assert_eq!(pixels.level(last, &mut out), small.level(0, &mut other));
        return (0..texture.level_count).all(|n| pixels.level(n, &mut out).is_ok_and(|level| !level.expect("is one of them").bytes.is_empty()));
    }
    let mesh = Mesh::read(&object);
    let Ok(Some(mesh)) = mesh else {
        return matches!(SkinnedRenderer::read(&object), Ok(Some(_))) || matches!(Material::read(&object), Ok(Some(_))) || matches!(Shader::read(&object), Ok(Some(_)));
    };
    mesh.sections.iter().filter_map(|section| mesh.indices(section).ok()).for_each(|indices| assert_eq!(indices.len(), indices.count()));
    mesh.shapes.iter().flat_map(|shape| &shape.frames).for_each(|frame| assert_eq!(frame.len(), frame.iter().count()));
    let held = if let Data::Held(bytes) = mesh.data { bytes } else { bytes };
    let Ok(vertices) = mesh.vertices(held) else { return false };
    let count = vertices.count();
    let some = || (0..count.min(1000)).chain([count, u32::MAX]);
    let mut all = vec![[0.0; 4]; count.min(1000) as usize];
    let attributes = [Attribute::Position, Attribute::Tangent, Attribute::Colour, Attribute::Uv(7), Attribute::Weights, Attribute::Bones];
    for channel in attributes.into_iter().filter_map(|attribute| vertices.channel(attribute)) {
        assert!(channel.fill(0, &mut all));
        assert!(some().all(|n| channel.floats(n).is_some() == (n < count)));
    }
    assert!(some().all(|n| vertices.influences(n).count() <= 4));
    assert!(vertices.streams().all(|stream| !stream.attributes.is_empty() && stream.bytes.len() % count.max(1) as usize == 0));
    true
}

// Samples of another file are taken from the object.
fn played(clip: &AnimationClip, bytes: &[u8]) -> bool {
    let held = match &clip.data {
        Data::Held(held) => held,
        Data::Streamed { range, .. } => bytes.get(range.start as usize..range.end as usize).unwrap_or(bytes),
    };
    let Ok(opened) = clip.clip(held) else { return false };
    let (mut player, joints) = (Player::default(), (0..clip.tracks.len() as u32).map(|n| (n % 5 != 0).then_some(n / 3)).collect::<Vec<_>>());
    let (mut pose, width) = ([Pose { rotation: [0.0; 4], translation: [0.0; 3], scale: [0.0; 3] }; 4], clip.tracks.iter().map(|track| track.width()).sum::<usize>());
    for at in [At::Sample(0), At::Seconds(clip.stop / 2.0), At::Sample(clip.samples()), At::Sample(1), At::Seconds(f32::NAN), At::Seconds(f32::NEG_INFINITY)] {
        player.pose(&opened, at, &joints, &mut pose);
        assert_eq!(player.values(&opened, at).len(), width, "each track has its numbers");
    }
    true
}

// A source that fails wherever it is read.
struct Empty(u64);

impl ReadAt for Empty {
    fn read_at(&self, _: u64, _: &mut [u8]) -> std::io::Result<()> {
        Err(std::io::ErrorKind::UnexpectedEof.into())
    }

    fn len(&self) -> u64 {
        self.0
    }
}

// Almost every change to saved bytes fails their checksum, which would hide what else is checked.
fn resealed(input: &[u8]) -> Option<Vec<u8>> {
    let (mark, rest) = input.split_first_chunk::<4>()?;
    let (form, rest) = rest.split_first_chunk::<4>()?;
    let body = rest.get(4..)?;
    Some(sealed(mark, u32::from_le_bytes(*form), |out| out.extend(body)))
}

fn read(input: &[u8], tables: Option<&ScrambleTables>) -> bool {
    let mut unpacker = Unpacker::default();
    archives(&input, tables, &mut unpacker).is_ok_and(|archives| archives.iter().all(|archive| files(archive, input, &mut unpacker)))
}

fn files(archive: &Archive, input: &[u8], unpacker: &mut Unpacker) -> bool {
    let (mut whole, mut half, mut read) = (Vec::new(), Vec::new(), true);
    for entry in archive.entries().filter(|entry| entry.size() <= MOST) {
        let (mut member, size) = (entry.open(&input, unpacker), entry.size() as usize);
        if member.range(0, size, &mut whole).is_err() {
            read = false;
            continue;
        }
        for (from, to) in [(0, size / 2), (size / 2, size)] {
            member.range(from as u64, to - from, &mut half).expect("reads as a part of the whole");
            assert!(half == whole[from..to]);
        }
        if entry.is_serialized() {
            _ = SerializedFile::read(&mut member, &Trees::default());
        }
    }
    read
}

/// Runs the reader of Unity's serialized files, and reads every value of the objects whose types it holds. A field must
/// be the same by name as in order, unless another has its name.
pub fn serialized(input: &[u8]) -> bool {
    indexed("level0", input, &indexer());
    let trees = Trees::default();
    let Ok(file) = SerializedFile::read(&mut &*input, &trees) else { return false };
    file.kinds().iter().for_each(|kind| _ = restated(&trees, kind));
    let mut bytes = Vec::new();
    for object in file.objects() {
        let Ok(tree) = file.tree(object.kind, &trees) else { continue };
        (&mut &*input).range(object.at, object.size as usize, &mut bytes).expect("lies in the file");
        if let Ok(held) = tree.object(&bytes) {
            let last = held.fields().last();
            if let Some((name, value)) = last.filter(|(name, _)| held.fields().filter(|field| field.0 == *name).count() == 1) {
                assert!(held.get(name).is_some_and(|found| same(found, value)));
            }
            fields(held);
        }
    }
    true
}

fn fields(held: Struct) {
    held.fields().for_each(|(_, value)| walk(value));
}

fn same(one: Value, other: Value) -> bool {
    match (one, other) {
        (Value::Struct(one), Value::Struct(other)) => one.fields().zip(other.fields()).all(|(one, other)| one.0 == other.0 && same(one.1, other.1)),
        (Value::Array(one), Value::Array(other)) => one.len() == other.len() && one.iter().zip(other).all(|(one, other)| same(one, other)),
        (one, other) => format!("{one:?}") == format!("{other:?}"),
    }
}

fn walk(value: Value) {
    match value {
        Value::Struct(held) => fields(held),
        Value::Array(held) => {
            assert_eq!(held.iter().count(), held.len());
            held.iter().for_each(walk);
        }
        _ => {}
    }
}
