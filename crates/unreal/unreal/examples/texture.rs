// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Writes the largest level of a texture to a DDS file:
//! `cargo run --example texture -- <folder of paks> /Game/Body/T_Hair_D hair.dds`

mod folder;

use std::error::Error;

use urtext_unreal::{Texture, Worker};

fn main() -> Result<(), Box<dyn Error>> {
    let [paks, name, to] = &std::env::args().skip(1).collect::<Vec<_>>()[..] else { return Err("give a folder of paks, a package and a file to write".into()) };
    let (game, mut worker) = (folder::open(paks)?, Worker::default());
    let mut loaded = game.package(name, &mut worker)?.ok_or("no such package")?.load()?;
    let texture = loaded.package.find(Texture::read)?.ok_or("it holds no texture")?;
    let format = texture.dxgi().ok_or_else(|| format!("{} has no DXGI format", texture.format))?;
    for level in &texture.levels {
        // The largest level may lie in a file that is not installed.
        let Some(pixels) = loaded.streams.pixels(level)? else { continue };
        std::fs::write(to, [&header(level.width, level.height, format)[..], pixels].concat())?;
        println!("{} {}x{} in {to}", texture.format, level.width, level.height);
        return Ok(());
    }
    Err("none of its levels is there".into())
}

// A DDS header with the DX10 extension, which names a DXGI format, for one 2D texture of one level.
fn header(width: u32, height: u32, format: u32) -> [u8; 148] {
    let mut words = [0u32; 37];
    words[0] = u32::from_le_bytes(*b"DDS ");
    (words[1], words[2]) = (124, 0x1007);
    (words[3], words[4]) = (height, width);
    (words[19], words[20], words[21]) = (32, 0x4, u32::from_le_bytes(*b"DX10"));
    words[27] = 0x1000;
    (words[32], words[33], words[35]) = (format, 3, 1);
    let mut bytes = [0; 148];
    bytes.as_chunks_mut::<4>().0.iter_mut().zip(words).for_each(|(at, word)| *at = word.to_le_bytes());
    bytes
}
