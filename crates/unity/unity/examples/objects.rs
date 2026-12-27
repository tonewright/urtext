// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Lists the objects of a serialized file, or of those in an archive, or shows the ones with a number.
//!
//! ```text
//! cargo run --release -p urtext-unity --example objects -- <file> [<object's number>]
//! ```
//!
//! If the game scrambled its archives, `URTEXT_TABLES` names the text file that holds the tables, in hexadecimal digits.

use std::error::Error;
use std::path::Path;

use urtext_unity::{Archive, Contents, OnDisk, Ranges, Refused, ScrambleTables, SerializedFile, Trees, Value};

const SHOWN: usize = 8;

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let path = args.next().ok_or("name a serialized file or an archive")?;
    let id = args.next().map(|id| id.parse()).transpose()?;
    let (disk, trees) = (OnDisk::open(Path::new(&path))?, Trees::default());
    let archives = archives(&disk)?;
    if archives.is_empty() {
        return objects(&mut &disk, &trees, id);
    }
    let mut contents = Contents::new(&archives[0], &disk);
    for archive in &archives {
        contents.turn_to(archive, &disk);
        for entry in archive.entries() {
            println!("{}: {} bytes", entry.path, entry.size);
            if entry.serialized {
                objects(&mut contents.member(entry), &trees, id)?;
            }
        }
    }
    Ok(())
}

// Returns the archives in a file, or none if it is a file of another kind.
fn archives(disk: &OnDisk) -> Result<Vec<Archive>, Box<dyn Error>> {
    let mut read = Archive::read(disk).map(|archive| vec![archive]);
    if let (Err(Refused::Magic), Some(path)) = (&read, std::env::var_os("URTEXT_TABLES")) {
        read = std::fs::read_to_string(path)?.parse::<ScrambleTables>()?.archives(disk);
    }
    match read {
        Err(Refused::Magic) => Ok(Vec::new()),
        read => Ok(read?),
    }
}

// Lists the objects of a file, or shows the one numbered `id`.
fn objects(source: &mut dyn Ranges, trees: &Trees, id: Option<i64>) -> Result<(), Box<dyn Error>> {
    let file = SerializedFile::read(source, trees)?;
    let Some(id) = id else {
        println!("Unity {}, format {}, {} objects", file.engine(), file.format(), file.objects().len());
        for object in file.objects() {
            let class = file.tree(object.kind, trees).map_or_else(|why| why.to_string(), |tree| tree.class().to_string());
            println!("{:20} {:10} bytes  {class}", object.id, object.size);
        }
        return Ok(());
    };
    let Some(object) = file.find(id) else {
        println!("no object {id}");
        return Ok(());
    };
    let (tree, mut bytes) = (file.tree(object.kind, trees)?, Vec::new());
    source.range(object.at, object.size as usize, &mut bytes)?;
    println!("{}", tree.class());
    for (name, value) in tree.object(&bytes)?.fields() {
        show(name, value, 1);
    }
    Ok(())
}

fn show(name: &str, value: Value, depth: usize) {
    print!("{:1$}{name}", "", depth * 2);
    match value {
        Value::Struct(held) => {
            println!(": {}", held.type_name());
            held.fields().for_each(|(name, value)| show(name, value, depth + 1));
        }
        Value::Array(held) => {
            println!(": {} of {}", held.len(), held.type_name());
            held.iter().take(SHOWN).for_each(|value| show("-", value, depth + 1));
        }
        Value::Bytes(held) => println!(": {} bytes", held.len()),
        value => println!(" = {value:?}"),
    }
}
