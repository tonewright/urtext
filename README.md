# Urtext

**Status:** partly built, 2026-12-26. Early: it reads what is [listed below](#what-it-reads), its interface may still change before 1.0, and it has no release on crates.io yet.

Read the files of games made with Unreal Engine 4.20 to 5.8 from Rust, without the engine: paks, IoStore containers, and
the textures, meshes, materials and properties in them.

- **For tools.** An extractor, a mod manager or a data miner links one crate, [`urtext-unreal`](crates/unreal/unreal), or
  runs the [`urtext` program](#the-command-line-tool).
- **Fast and small.** [2 to 3 times faster](#how-fast-it-is) than the library most tools read through, in under a third
  of its memory.
- **Safe on any file.** Every length is checked before it is used, and each reader is fuzzed. A damaged or hostile file is
  refused, with what is wrong.
- **Never a guess.** What it does not know, it refuses by name, rather than give you something that looks right.
- **No game built in.** How a game departs from the stock engine is a field you set. It ships no key, reads no running
  game and opens no network.

## Use it

```toml
[dependencies]
urtext-unreal = { git = "https://github.com/tonewright/urtext" }
```

```rust,no_run
use std::path::Path;
use urtext_unreal::{archives, All, Departures, Game, Key, Keys, Mounted, OnDisk, PakDepartures, Texture, Worker};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // The game's files, and its keys where it has any.
    let mut files = Vec::new();
    for file in Path::new("Game/Content/Paks").read_dir()? {
        let path = file?.path();
        if path.is_dir() {
            continue;
        }
        files.push((path.file_name().unwrap_or_default().to_string_lossy().into_owned(), OnDisk::open(&path)?));
    }
    let keys: Keys = ["your game's key, 64 hexadecimal digits".parse::<Key>()?].into_iter().collect();

    // Mounted over each other as the engine does.
    let mut mounted = Mounted::default();
    for archive in archives(files) {
        // Refused with `NoKey` where none of the keys opens it: a tool may leave that one out and go on.
        archive.open(&keys, PakDepartures::STOCK, &All)?;
        mounted.mount(archive);
    }
    let game = Game::new(mounted, Departures::STOCK);

    // One package, by the name the game gives it or its file's path.
    let mut worker = Worker::default();
    let package = game.package("/Game/Characters/T_Hair_D", &mut worker)?.ok_or("no such package")?;
    let mut loaded = package.load()?;
    if let Some(texture) = loaded.package.find(Texture::read)? {
        for level in &texture.levels {
            let pixels = loaded.streams.pixels(level)?;
            println!("{} {}x{}, {:?} bytes", texture.format, level.width, level.height, pixels.map(<[u8]>::len));
        }
    }
    Ok(())
}
```

The threads are yours: any number read one `Game`, each with its own `Worker`. Three complete programs are in
[examples](crates/unreal/unreal/examples):

| Example | What it does |
| :--- | :--- |
| [`texture`](crates/unreal/unreal/examples/texture.rs) | writes a texture to a DDS file |
| [`mesh`](crates/unreal/unreal/examples/mesh.rs) | writes a skeletal or static mesh to an OBJ file |
| [`properties`](crates/unreal/unreal/examples/properties.rs) | prints what every object of a game states, on every core |

A game that ships its packages without property names needs a `.usmap` file, which its players make and share:
`game.with_mappings(Mappings::read(&bytes)?)`.

## The command-line tool

```sh
cargo install --locked --git https://github.com/tonewright/urtext urtext
urtext list --keys keys.txt Game/Content/Paks
urtext extract --to out --under /Characters/ --keys keys.txt Game/Content/Paks
urtext show --under /Characters/ --mappings game.usmap --keys keys.txt Game/Content/Paks
```

`show` writes a line of JSON for each package: its imports, and its objects with their properties and what a texture, a
material or a mesh is made of. `urtext help` lists the options, those for a game whose engine departs among them; a file of
them, given as `@game.txt`, saves typing them again. Git Bash rewrites a word that begins with `/`: write `Characters/`, or
set `MSYS_NO_PATHCONV=1`.

## What it reads

| | Unreal 4 | Unreal 5 | Tried on |
| :--- | :--- | :--- | :--- |
| Paks, encrypted or not | 4.20 to 4.27 | 5.0 to 5.8 | a game of 4.26; 5.8; paks other tools wrote |
| IoStore containers | 4.25 to 4.27 | 5.0 to 5.8 | 5.8; containers other tools wrote |
| Packages, their properties and data tables | 4.20 to 4.27 | 5.0 to 5.8 | the game; 4.27, 5.4 to 5.6, 5.8 |
| 2D textures, every level | 4.20 to 4.27 | 5.0 to 5.8 | the game; 5.4 to 5.6, 5.8 |
| Skeletal meshes, skeletons, morph targets | 4.26, 4.27 | 5.0 to 5.8 | the game; 5.8 |
| Static meshes | 4.26, 4.27 | 5.0 to 5.8 | the game; 5.8 |
| Materials and instances: parents, textures, switches | 4.26, 4.27 | 5.0 to 5.8 | the game; 5.6, 5.8 |
| Shader libraries, each shader's code | 4.26, 4.27 | 5.0 to 5.8 | the game; the lists alone of 5.4 |

A container's packages read from 4.26 on. A release not named under *tried on* was read from files made for the tests
alone. Blocks may be packed by Oodle (Kraken,
Mermaid, Selkie, Leviathan), LZ4, Zlib, Gzip or Zstandard. [CHECKED](docs/CHECKED.md) says what each was compared with.

It does not read:

- animation, sound, virtual textures, or cube, array and volume textures;
- Nanite's clusters: a mesh Nanite draws says so, and gives the simpler one drawn in its place;
- in a package without property names, an object of a class made in the game's editor, nor one holding a struct the engine
  writes its own way that is not known yet;
- the shader maps Unreal 5 keeps in a material;
- paks before version 5 or after 12, IoStore tables after version 9, Oodle's older codecs, or a `.usmap` packed with Brotli.

It writes no pak, PNG or glTF. For any of these, use [CUE4Parse](https://github.com/FabianFG/CUE4Parse) from .NET, or
[repak](https://github.com/trumank/repak) and [retoc](https://github.com/trumank/retoc) from Rust.

## How fast it is

Beside CUE4Parse, the library FModel reads through, over one game's character files on one machine: the time each took, and
the most memory it held.

| Work | Threads | Urtext | CUE4Parse |
| :--- | ---: | ---: | ---: |
| Open every pak's index | 16 | 191 ms, 256 MB | 639 ms, 925 MB |
| Extract the packages whole | 1 | 4.0 s, 277 MB | 9.4 s, 1,533 MB |
| Extract the packages whole | 16 | 416 ms, 459 MB | 1.1 s, 2,424 MB |
| Take every level of the textures out | 1 | 4.1 s, 278 MB | 8.2 s, 1,630 MB |
| Take every level of the textures out | 16 | 467 ms, 558 MB | 1.6 s, 5,985 MB |

Both extracted the same bytes. CUE4Parse ran its managed Oodle decoder; Oodle's own, which it can be given, was not
timed. [BENCHMARKS](docs/BENCHMARKS.md) says how it was measured, and how to run both over a game of yours.

Cargo takes a profile from the workspace being built, never from a dependency. A tool built for size, or run in debug,
should ask for speed where the bytes are:

```toml
[profile.release.package."*"] # or profile.dev
opt-level = 3
```

## What it needs

- Rust 1.89 or later, and a C compiler, which builds Zstandard.
- A 64-bit system. Windows and Linux are tested on every change, on x86-64.
- A program that links it is distributed under the [GPL](#licence).

## Find your way

- [The crates](CLAUDE.md#layers): each part stands alone, down to the codecs.
- [CONTRIBUTING](CONTRIBUTING.md): your first change, the checks, and how a commit is written.
- [DECISIONS](DECISIONS.md): every doc, a line each. [DESIGN](docs/DESIGN.md) says why it is as it is and where it is going.
- [CHANGELOG](CHANGELOG.md), and [SECURITY](SECURITY.md) for a flaw best told in private.

## Licence

[GPL-3.0-or-later](LICENSE). What it derives from is in [NOTICES](NOTICES.md). Unreal Engine and Oodle are Epic Games'
trademarks; Urtext is not theirs.
