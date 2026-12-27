// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Lists the objects of a serialized file, or shows one of them.
//!
//! ```text
//! cargo run --release -p urtext-unity --example objects -- <file> [<object's number>]
//! ```

use std::error::Error;
use std::path::Path;

use urtext_unity::{OnDisk, Ranges, SerializedFile, Trees, Value};

const SHOWN: usize = 8;

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let path = args.next().ok_or("name a serialized file")?;
    let (disk, trees) = (OnDisk::open(Path::new(&path))?, Trees::default());
    let mut source = &disk;
    let file = SerializedFile::read(&mut source, &trees)?;
    let Some(id) = args.next() else {
        println!("Unity {}, format {}, {} objects", file.engine(), file.format(), file.objects().len());
        for object in file.objects() {
            let class = file.tree(object.kind, &trees).map_or_else(|why| why.to_string(), |tree| tree.class().to_string());
            println!("{:20} {:10} bytes  {class}", object.id, object.size);
        }
        return Ok(());
    };
    let object = file.find(id.parse()?).ok_or("the file has no object of this number")?;
    let (tree, mut bytes) = (file.tree(object.kind, &trees)?, Vec::new());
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
