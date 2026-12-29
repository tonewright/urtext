// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::path::PathBuf;
use std::time::Instant;

use given::{each, number};
use urtext_unity::animation::{At, Moves, Player};
use urtext_unity::assets::{Attribute, Data};
use urtext_unity::{AnimationClip, FileId, Game, Indexer, Loaded, Material, Mesh, OnDisk, Opened, Refused, ScrambleTables, Struct, Texture, Trees, Value, Wanted, Worker};

use crate::assets::{closed, indexer, pages, read, tables, walk};
use crate::{passed, told};

#[derive(Clone, Copy)]
enum Work {
    Materials,
    Meshes,
    Textures,
    Animations,
}

const ALL: [(&str, Work); 4] = [("animations", Work::Animations), ("materials", Work::Materials), ("meshes", Work::Meshes), ("textures", Work::Textures)];

struct Asked {
    folders: Vec<PathBuf>,
    tables: Option<ScrambleTables>,
    trees: Option<PathBuf>,
    list: Option<PathBuf>,
    under: String,
    every: usize,
    threads: usize,
    passes: usize,
}

/// Times reading every material, mesh, texture or animation that some files of a Unity game hold, from opening the files on, or prints a
/// digest of each.
pub fn read_assets(mut words: impl Iterator<Item = String>) -> Result<(), String> {
    let work = words.next().unwrap_or_default();
    let works: Vec<(&str, Work)> = ALL.into_iter().filter(|(name, _)| work == *name || work == "digest").collect();
    if works.is_empty() {
        return Err("give what to read: materials, meshes, textures, animations or digest".into());
    }
    let asked = asked(words)?;
    let mut files = Vec::new();
    for folder in &asked.folders {
        walk(folder, &mut files).map_err(|why| format!("{}: {why}", folder.display()))?;
    }
    files.sort();
    let trees = trees(&asked, &files)?;
    let files: Vec<_> = files.into_iter().filter(|(path, _)| path.to_string_lossy().contains(&asked.under)).step_by(asked.every).collect();
    if let Some(list) = &asked.list {
        let paths: Vec<_> = files.iter().map(|(path, _)| path.to_string_lossy()).collect();
        std::fs::write(list, paths.join("\n")).map_err(|why| format!("the list: {why}"))?;
    }
    for (name, wanted) in works {
        let (mut times, mut held) = (Vec::new(), Held::default());
        for _ in 0..if work == "digest" { 1 } else { asked.passes } {
            let indexer = indexer(Wanted::new(wanted.classes().iter().copied()), asked.tables.as_ref()).with_trees(Trees::saved(&trees).map_err(|why| why.to_string())?);
            let from = Instant::now();
            held = pass(wanted, indexer, &files, asked.threads, work == "digest")?;
            times.push(passed(from));
        }
        if work == "digest" {
            println!("{name} digest {:016x} over {}, {} not read", held.digest, held.read, held.refused);
        } else {
            told(&format!("{name}, {} threads", asked.threads), times, &format!("{} read, {} not, {:.1} MB", held.read, held.refused, held.size as f64 / 1e6));
        }
    }
    Ok(())
}

// Only some of a game's files hold type trees, and another tool has them built in, so that finding them is not timed. They are
// kept in a file for later runs, as finding them also takes more memory than the work.
fn trees(asked: &Asked, files: &[(PathBuf, u64)]) -> Result<Vec<u8>, String> {
    if let Some(kept) = asked.trees.as_ref().and_then(|at| std::fs::read(at).ok()) {
        return Ok(kept);
    }
    let classes: Vec<i32> = ALL.iter().flat_map(|(_, work)| work.classes()).copied().collect();
    let (_, game) = read(indexer(Wanted::new(classes), asked.tables.as_ref()), files, 16)?;
    let found = game.trees().bytes();
    asked.trees.iter().try_for_each(|at| std::fs::write(at, &found)).map_err(|why| format!("the type trees: {why}"))?;
    Ok(found)
}

#[derive(Default)]
struct Held {
    read: u64,
    refused: u64,
    size: u64,
    // The sum of the assets' own, as each tool has an order of its own.
    digest: u64,
}

#[derive(Default)]
struct Reader {
    worker: Worker,
    streamed: Vec<u8>,
    unpacked: Vec<u8>,
    player: Player,
}

fn pass(work: Work, indexer: Indexer, files: &[(PathBuf, u64)], threads: usize, digest: bool) -> Result<Held, String> {
    let order: Vec<usize> = (0..files.len()).collect();
    let pages = pages(&indexer, files, &order, threads)?;
    let game = indexer.game(closed(files, pages)).map_err(|why| why.to_string())?;
    let mut holding: Vec<(FileId, Vec<i64>)> = Vec::new();
    for asset in game.catalogue().assets() {
        match holding.last_mut() {
            Some((file, ids)) if *file == asset.file => ids.push(asset.id),
            _ => holding.push((asset.file, vec![asset.id])),
        }
    }
    let all = each(&holding, threads, |reader: &mut Reader, (file, ids)| {
        let mut held = Held::default();
        let Ok(opened) = game.open(*file, &mut reader.worker) else { return Held { refused: ids.len() as u64, ..held } };
        for &id in ids {
            let mut whole = digest.then(crc32fast::Hasher::new);
            let read = game.load(&opened, id, &mut reader.worker).and_then(|loaded| {
                work.read(&game, &opened, &loaded, reader, &mut |bytes| {
                    held.size += bytes.len() as u64;
                    whole.iter_mut().for_each(|whole| whole.update(std::hint::black_box(bytes)));
                })
            });
            match read {
                Ok(()) => held.read += 1,
                Err(_) => held.refused += 1,
            }
            held.digest = held.digest.wrapping_add(whole.map_or(0, |whole| whole.finalize().into()));
        }
        held
    });
    Ok(all.into_iter().fold(Held::default(), |all, held| Held {
        read: all.read + held.read,
        refused: all.refused + held.refused,
        size: all.size + held.size,
        digest: all.digest.wrapping_add(held.digest),
    }))
}

impl Work {
    fn classes(self) -> &'static [i32] {
        match self {
            Work::Materials => Material::CLASSES,
            Work::Meshes => Mesh::CLASSES,
            Work::Textures => Texture::CLASSES,
            Work::Animations => AnimationClip::CLASSES,
        }
    }

    fn read(self, game: &Game<OnDisk>, from: &Opened, loaded: &Loaded, reader: &mut Reader, take: &mut dyn FnMut(&[u8])) -> Result<(), Refused> {
        let (object, other) = (loaded.fields()?, Refused::Malformed("the class"));
        match self {
            Work::Materials => material(&Material::read(&object)?.ok_or(other)?, take),
            Work::Meshes => {
                let mesh = Mesh::read(&object)?.ok_or(other)?;
                let bytes = game.fetch(from, &mesh.data, &mut reader.worker, &mut reader.streamed)?;
                vertices(&mesh, bytes, take)?;
            }
            Work::Textures => {
                let texture = Texture::read(&object)?.ok_or(other)?;
                let bytes = game.fetch(from, &texture.data, &mut reader.worker, &mut reader.streamed)?;
                let pixels = texture.pixels(bytes)?;
                // AnimeStudio unpacks only the largest level.
                let levels = if texture.is_packed() { 1 } else { pixels.level_count() };
                for n in 0..levels {
                    pixels.level(n, &mut reader.unpacked)?.iter().for_each(|level| take(level.bytes));
                }
            }
            Work::Animations => {
                let clip = AnimationClip::read(&object)?.ok_or(other)?;
                let bytes = game.fetch(from, &clip.data, &mut reader.worker, &mut reader.streamed)?;
                animation(&clip, bytes, packed_by_acl(&object), &mut reader.player, take)?;
            }
        }
        Ok(())
    }
}

fn material(material: &Material, take: &mut dyn FnMut(&[u8])) {
    let mut named = |name: &str, numbers: &[f32]| {
        take(name.as_bytes());
        numbers.iter().for_each(|number| take(&number.to_le_bytes()));
    };
    for texture in &material.textures {
        named(texture.name, &[texture.scale, texture.offset].concat());
    }
    material.floats.iter().for_each(|&(name, float)| named(name, &[float]));
    material.colours.iter().for_each(|(name, colour)| named(name, colour));
    material.textures.iter().for_each(|texture| take(&texture.texture.map_or(0, |to| to.id).to_le_bytes()));
}

// Decodes every number of every vertex and blend shape, as AnimeStudio does. The digest is of the positions and indices, as
// the two keep the others in different forms.
fn vertices(mesh: &Mesh, bytes: &[u8], take: &mut dyn FnMut(&[u8])) -> Result<(), Refused> {
    let vertices = mesh.vertices(bytes)?;
    let numbers: Vec<Vec<[f32; 4]>> = [Attribute::Normal, Attribute::Tangent, Attribute::Colour]
        .into_iter()
        .chain((0..8).map(Attribute::Uv))
        .filter_map(|attribute| vertices.channel(attribute))
        .map(|channel| {
            let mut all = vec![[0.0; 4]; vertices.count() as usize];
            channel.fill(0, &mut all);
            all
        })
        .collect();
    let influences: Vec<_> = (0..vertices.count()).flat_map(|n| vertices.influences(n)).collect();
    let shapes: Vec<Vec<_>> = mesh.shapes.iter().flat_map(|shape| &shape.frames).map(|frame| frame.iter().collect()).collect();
    std::hint::black_box((numbers, influences, shapes));
    let positions: Vec<[f32; 3]> = (0..vertices.count()).filter_map(|n| vertices.position(n)).collect();
    positions.iter().for_each(|position| take(&position.map(f32::to_le_bytes).concat()));
    for section in &mesh.sections {
        let indices: Vec<u32> = mesh.indices(section)?.collect();
        indices.iter().for_each(|index| take(&index.to_le_bytes()));
    }
    Ok(())
}

// Plays every sample. What is taken is what AnimeStudio decodes as well: the transforms that ACL packed, and of a clip whose
// samples lie in another file only the first sample, as AnimeStudio leaves those out.
fn animation(clip: &AnimationClip, bytes: &[u8], packed: usize, player: &mut Player, take: &mut dyn FnMut(&[u8])) -> Result<(), Refused> {
    let (opened, apart) = (clip.clip(bytes)?, matches!(clip.data, Data::Streamed { .. }));
    let transforms = clip.tracks.iter().take_while(|track| matches!(track.moves, Moves::Rotation | Moves::Translation | Moves::Scale)).map(|track| track.width());
    // It multiplies where a division would give another time in the last bit.
    let (packed, step) = (packed.min(transforms.sum()), 1.0 / clip.sample_rate);
    for n in 0..clip.samples() {
        let values = std::hint::black_box(player.values(&opened, At::Seconds(n as f32 * step)));
        if n == 0 || !apart {
            values[..packed].iter().for_each(|value| take(&value.to_le_bytes()));
        }
    }
    Ok(())
}

fn packed_by_acl(clip: &Struct) -> usize {
    let mut at = *clip;
    for name in ["m_MuscleClip", "m_Clip", "data", "m_aclClip"] {
        let Some(Value::Struct(part)) = at.get(name) else { return 0 };
        at = part;
    }
    if let Some(Value::Unsigned(count)) = at.get("m_CurveCount") { count as usize } else { 0 }
}

fn asked(mut words: impl Iterator<Item = String>) -> Result<Asked, String> {
    let mut asked = Asked { folders: Vec::new(), tables: None, trees: None, list: None, under: String::new(), every: 1, threads: 1, passes: 5 };
    while let Some(word) = words.next() {
        let mut value = || words.next().ok_or_else(|| format!("{word} takes a value"));
        match &*word {
            "--tables" => asked.tables = Some(tables(&value()?)?),
            "--trees" => asked.trees = Some(value()?.into()),
            "--list" => asked.list = Some(value()?.into()),
            "--under" => asked.under = value()?,
            "--every" => asked.every = number(&value()?)?,
            "--threads" => asked.threads = number(&value()?)?,
            "--passes" => asked.passes = number(&value()?)?,
            option if option.starts_with('-') => return Err(format!("{option} is not an option of unity")),
            folder => asked.folders.push(folder.into()),
        }
    }
    if asked.folders.is_empty() { Err("name the folders of a Unity game".into()) } else { Ok(asked) }
}
