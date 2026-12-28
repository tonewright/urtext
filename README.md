<h1 align="center">Urtext</h1>

<p align="center">Read the files of Unreal Engine games in Rust, without the engine.</p>

<p align="center">
  <a href="https://github.com/tonewright/urtext/actions/workflows/check.yml"><img src="https://github.com/tonewright/urtext/actions/workflows/check.yml/badge.svg?branch=main&amp;event=push" alt="Check Urtext"></a>
  <img src="https://img.shields.io/badge/Unreal%20Engine-4.20%20to%205.8-d9c08a?labelColor=161920" alt="Unreal Engine 4.20 to 5.8">
  <img src="https://img.shields.io/badge/Rust-1.89%2B-d9c08a?labelColor=161920" alt="Rust 1.89 or later">
  <a href="LICENSE"><img src="https://img.shields.io/badge/licence-GPL--3.0--or--later-d9c08a?labelColor=161920" alt="Licence: GPL-3.0-or-later"></a>
</p>

<p align="center">
  <a href="#install">Install</a> ·
  <a href="#command-line">Command line</a> ·
  <a href="#library">Library</a> ·
  <a href="#formats">Formats</a> ·
  <a href="#performance">Performance</a> ·
  <a href="docs/DESIGN.md">Design</a>
</p>

Open paks and IoStore containers, and read the textures, meshes, animations, materials and properties inside.
Urtext is a library for tools that work with a game's files, and a program for the command line.

- **Fast.** On one thread it read one Unreal game [1.7 to 21 times as fast](#performance) as CUE4Parse, and one Unity
  game 2.9 to 9.1 times as fast as AnimeStudio, in less than a third of the memory.
- **Exact.** A version or format it does not know gives an error that names it, never a guess.
- **Safe with untrusted files.** A damaged file gives an error that says what is wrong. Every reader is fuzzed.
- **Ready for modified engines.** Where a game changed a format, you set a field that says how.

Urtext ships no keys, opens no network connection and reads no running game.

## Install

Build the program with Cargo:

```sh
cargo install --locked --git https://github.com/tonewright/urtext --tag v0.1.0 urtext
```

To use the library, add this to your `Cargo.toml`:

```toml
[dependencies]
urtext-unreal = { git = "https://github.com/tonewright/urtext", tag = "v0.1.0" }
```

Before 1.0 any minor version may change the interface, and the [changelog](CHANGELOG.md) says how to move. Urtext is not
on crates.io. It needs Rust 1.89 or later, a C compiler and a 64-bit system. It is tested on x86-64 Windows and Linux.

## Command line

```sh
urtext list --keys keys.txt Game/Content/Paks
urtext extract --to out --under /Characters/ --keys keys.txt Game/Content/Paks
urtext show --under /Characters/ --mappings game.usmap --keys keys.txt Game/Content/Paks
```

| Command | What it does |
| :--- | :--- |
| `list` | prints the path of every file |
| `extract` | writes the files into a folder |
| `show` | prints a line of JSON for each package: its imports, objects and properties, and a summary of each texture, material, mesh, animation and montage |

Name every folder that holds paks, as folders inside it are not searched. `urtext help` lists all the options. Git Bash
rewrites an argument that begins with `/`: write `Characters/` there, or set `MSYS_NO_PATHCONV=1`.

| Your game | What to add |
| :--- | :--- |
| encrypts its files | `--keys`, a text file of its AES keys, each 64 hexadecimal digits |
| stores no property names, like most Unreal 5 games | `--mappings`, the game's `.usmap` file, which its players make and share. Use one made for your build of the game, as another can give wrong values |
| fails with "version 0 is not supported" or "the engine version is needed" | `--unstated 522`, for Unreal 4.26 and 4.27 |
| changed the engine's formats | the options at the end of `urtext help`. Keep them in a file and give it as `@game.txt` |

## Library

Print the size of every mip of a texture:

```rust,no_run
use std::path::Path;
use urtext_unreal::{archives, All, Departures, Game, Key, Keys, Mounted, OnDisk, PakDepartures, Texture, Worker};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // The game's keys. If its files are not encrypted, use `Keys::default()`.
    let keys: Keys = ["64 hexadecimal digits".parse::<Key>()?].into_iter().collect();

    // Mount its archives in the engine's order, so that a patch replaces what it patches.
    let mut files = Vec::new();
    for file in Path::new("Game/Content/Paks").read_dir()? {
        let file = file?;
        if file.file_type()?.is_file() {
            files.push((file.file_name().to_string_lossy().into_owned(), OnDisk::open(&file.path())?));
        }
    }
    let mut mounted = Mounted::default();
    for archive in archives(files) {
        // Fails with `NoKey` if no key fits. A tool may skip that archive and go on.
        archive.open(&keys, PakDepartures::STOCK, &All)?;
        mounted.mount(archive);
    }
    let game = Game::new(mounted, Departures::STOCK);

    // Read a package by its path in the game, then the pixels of its texture.
    let mut worker = Worker::default();
    let package = game.package("/Game/Characters/T_Hair_D", &mut worker)?.ok_or("no such package")?;
    let mut loaded = package.load()?;
    let texture = loaded.package.find(Texture::read)?.ok_or("no texture in it")?;
    for level in &texture.levels {
        // `None` if the game does not hold this mip.
        let size = loaded.streams.pixels(level)?.map(<[u8]>::len);
        println!("{} {}x{}: {size:?} bytes", texture.format, level.width, level.height);
    }
    Ok(())
}
```

| Task | Start with |
| :--- | :--- |
| List the files, or read one as it is | `Game::files`, then `Mounted::paths` or `Mounted::read` |
| Read a texture | `Texture::read`, `Streams::pixels` |
| Read a mesh | `SkeletalMesh::read` or `StaticMesh::read`, then `Streams::buffers` |
| Play an animation, or see what a montage plays | `AnimSequence::read`, `Streams::clip`, `animation::Player`; `AnimMontage::read` |
| Read a material | `Material::read` |
| Read any object's properties, or a data table | `Object::properties`, `find_value`; `DataTable::read` |
| Read a package without property names | `Mappings::read`, `Game::with_mappings` |
| Read a game with a modified engine, or packages that state no version | `PakDepartures`, `Departures` |

Any number of threads can read one `Game`, each with its own `Worker`. Pixels come as the game stores them, and
[Tessitura](https://github.com/tonewright/tessitura) decodes them. For the full API, run
`cargo doc --open -p urtext-unreal --no-deps` in a checkout.

Three [examples](crates/unreal/unreal/examples) show more: `texture` writes a DDS file, `mesh` an OBJ file, and
`properties` reads objects on every core. Each begins with the command that runs it. Set `URTEXT_KEYS` to the game's
keys, separated by spaces, and `URTEXT_USMAP` to the path of its `.usmap` file.

If your tool is built for size, or runs in debug, set `opt-level = 3` under `[profile.release.package."*"]` or
`[profile.dev.package."*"]`. Cargo takes this from your workspace alone.

## Formats

| | Unreal 4 | Unreal 5 | Tested on real files of |
| :--- | :--- | :--- | :--- |
| Paks, encrypted or not | 4.20 to 4.27 | 5.0 to 5.8 | 4.26, 5.8 |
| IoStore containers | 4.25 to 4.27 | 5.0 to 5.8 | 5.8 |
| Packages, properties and data tables | 4.20 to 4.27 | 5.0 to 5.8 | 4.26, 4.27, 5.4 to 5.6, 5.8 |
| 2D textures, every mip | 4.20 to 4.27 | 5.0 to 5.8 | 4.26, 5.4 to 5.6, 5.8 |
| Skeletal meshes, skeletons, morph targets | 4.26, 4.27 | 5.0 to 5.8 | 4.26, 5.8 |
| Static meshes | 4.26, 4.27 | 5.0 to 5.8 | 4.26, 5.5, 5.6, 5.8 |
| Animations packed by [ACL](https://github.com/nfrechette/acl), and montages | 4.26, 4.27 | | 4.26 |
| Materials: parents, textures, switches | 4.26, 4.27 | 5.0 to 5.8 | 4.26, 5.6, 5.8 |
| Shader libraries | 4.26, 4.27 | 5.0 to 5.8 | 4.26, and the lists alone of 5.4 |

Other versions are tested only on files that the tests make. [CHECKED](docs/CHECKED.md) says what each reader was compared
with. Packages in a container are read from 4.26 on. Files can be compressed with Oodle (Kraken, Mermaid, Selkie,
Leviathan), LZ4, Zlib, Gzip or Zstandard.

Urtext does not read sounds, and [other things](docs/CHECKED.md#not-read).
[CUE4Parse](https://github.com/FabianFG/CUE4Parse) reads more kinds of asset, and has a permissive licence. To write paks
or containers, use [repak](https://github.com/trumank/repak) or [retoc](https://github.com/trumank/retoc).

**Unity** is on `main`, and in no release yet. [`urtext-unity`](crates/unity/unity) opens the archives of 5.3 to 6.6,
indexes a game, and reads objects of 5.5 to 6.4, animations of 2018 on, and meshes, textures and materials of 2019 on
(tried on 2019.4). You supply the tables of a scrambled archive (`mhy1`), and the layout of a class without a type tree.

## Performance

[![Time to extract packages, read textures and decode meshes on one thread, for Urtext and CUE4Parse](docs/speed.svg)](docs/BENCHMARKS.md)

| Work on 16 threads | Urtext | CUE4Parse |
| :--- | ---: | ---: |
| Open every pak | 188 ms, 259 MB | 659 ms, 927 MB |
| Extract the packages | 407 ms, 309 MB | 1.1 s, 2,653 MB |
| Read every mip of the textures | 449 ms, 407 MB | 1.8 s, 7,233 MB |
| Decode every vertex of the meshes | 103 ms, 278 MB | 2.6 s, 3,887 MB |
| Decode every sample of the animations | 48 ms, 150 MB | 2.3 s, 3,359 MB |

| Work on 16 threads | Urtext | AnimeStudio |
| :--- | ---: | ---: |
| Read the materials | 179 ms, 58 MB | 4.5 s, 12,531 MB |
| Decode every vertex of the meshes | 216 ms, 113 MB | 2.8 s, 1,620 MB |
| Read the textures | 594 ms, 620 MB | 3.1 s, 12,543 MB |
| Decode every sample of the animations | 177 ms, 114 MB | 3.1 s, 14,962 MB |

Each figure is the time and the most memory, for part of an Unreal 4.26 or Unity 2019.4 game, with .NET's server garbage
collector for AnimeStudio. [Benchmarks](docs/BENCHMARKS.md) says how the work differs, and how to measure your game.

## Crates

| Crate | What it does |
| :--- | :--- |
| [`urtext-unreal`](crates/unreal/unreal) | reads Unreal Engine games. The other crates in its folder are its parts |
| [`urtext-unity`](crates/unity/unity) | reads Unity games: archives, an index, and the objects inside, on `main` only |
| [`urtext`](tools/urtext) | the program for the command line |
| [`kraken`](crates/base/kraken) | decodes Oodle's Kraken, Mermaid, Selkie and Leviathan |
| [`bc7prep`](crates/base/bc7prep), [`crunch`](crates/base/crunch) | decode textures: BC7 blocks that Oodle Texture rearranged, and those that Crunch packed |

## Project

[Changelog](CHANGELOG.md) · [Contributing](CONTRIBUTING.md) · [Security](SECURITY.md) · [Credits](NOTICES.md)

Licensed under [GPL-3.0-or-later](LICENSE). A program you distribute with Urtext in it must be under the GPL too.
