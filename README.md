# Urtext

[![Check Urtext](https://github.com/tonewright/urtext/actions/workflows/check.yml/badge.svg?branch=main&event=push)](https://github.com/tonewright/urtext/actions/workflows/check.yml)
[![Licence: GPL-3.0-or-later](https://img.shields.io/badge/licence-GPL--3.0--or--later-blue)](LICENSE)
[![Rust 1.89 or later](https://img.shields.io/badge/rust-1.89%2B-orange)](Cargo.toml)

**Read the files of Unreal Engine games, without the engine.**

Urtext is a Rust library and a command-line tool. It opens the paks and IoStore containers of games made with Unreal
Engine 4.20 to 5.8, and reads the textures, meshes, materials and properties inside.

- **Fast.** On one Unreal 4.26 game it was [1.7 to 4.8 times as fast on one thread](#speed) as CUE4Parse, the library
  behind FModel, in less than a third of the memory.
- **Safe on damaged files.** Every length is checked before it is used, and every reader is fuzzed.
- **Strict.** A version or format it does not know gives an error that names it, never a guess.
- **Open to modified engines.** Where a game changed a format, you set a field that says how.

Urtext ships no keys or tables, opens no network connection and reads no running game.

## Command line

Download the program from [the releases](https://github.com/tonewright/urtext/releases), or build it:

```sh
cargo install --locked --git https://github.com/tonewright/urtext --tag v0.1.0 urtext
```

```sh
urtext list --keys keys.txt Game/Content/Paks
urtext extract --to out --under /Characters/ --keys keys.txt Game/Content/Paks
urtext show --under /Characters/ --mappings game.usmap --keys keys.txt Game/Content/Paks
```

| Command | What it does |
| :--- | :--- |
| `list` | prints the path of every file |
| `extract` | writes the files into a folder |
| `show` | prints a line of JSON for each package: its imports, its objects and their properties, and a summary of each texture, material and mesh |

`keys.txt` is a text file with the game's AES keys, each 64 hexadecimal digits. Leave `--keys` out if the game's files
are not encrypted. Name every folder that holds paks: subfolders are not searched.

`urtext help` lists the options. You can keep them in a file and give it as `@game.txt`. Git Bash rewrites an argument
that begins with `/`: write `Characters/`, or set `MSYS_NO_PATHCONV=1`.

Some games ship packages without property names. These need the game's `.usmap` file, which its players make and share.
Use the one made for your build of the game: another can give wrong values.

If packages fail with "the engine version is needed", state it: `--unstated 522` for 4.26 and 4.27, or
`Departures::unstated` in the library.

## Library

```toml
[dependencies]
urtext-unreal = { git = "https://github.com/tonewright/urtext", tag = "v0.1.0" }
```

This reads one texture:

```rust,no_run
use std::path::Path;
use urtext_unreal::{archives, All, Departures, Game, Key, Keys, Mounted, OnDisk, PakDepartures, Texture, Worker};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Open the game's archives. If the game does not encrypt them, use `Keys::default()`.
    let mut files = Vec::new();
    for file in Path::new("Game/Content/Paks").read_dir()? {
        let path = file?.path();
        if path.is_dir() {
            continue;
        }
        files.push((path.file_name().unwrap_or_default().to_string_lossy().into_owned(), OnDisk::open(&path)?));
    }
    let keys: Keys = ["your game's key, 64 hexadecimal digits".parse::<Key>()?].into_iter().collect();

    // Mount them in the engine's order, so that a patch replaces what it patches.
    let mut mounted = Mounted::default();
    for archive in archives(files) {
        // This fails with `NoKey` if no key fits. A tool may skip that archive and go on.
        archive.open(&keys, PakDepartures::STOCK, &All)?;
        mounted.mount(archive);
    }
    let game = Game::new(mounted, Departures::STOCK);

    // Open one package, by its game path or its file path.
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

Any number of threads can read one `Game`, each with its own `Worker`. `game.with_mappings(Mappings::read(&bytes)?)`
adds a `.usmap` file. Three complete programs are in [examples](crates/unreal/unreal/examples):

| Example | What it does |
| :--- | :--- |
| [`texture`](crates/unreal/unreal/examples/texture.rs) | writes a texture to a DDS file |
| [`mesh`](crates/unreal/unreal/examples/mesh.rs) | writes a skeletal or static mesh to an OBJ file |
| [`properties`](crates/unreal/unreal/examples/properties.rs) | prints the properties of every object, on every core |

Run one from a checkout. `URTEXT_KEYS` holds the game's keys, separated by spaces, and `URTEXT_USMAP` the path of its
`.usmap` file:

```sh
cargo run --release -p urtext-unreal --example texture -- Game/Content/Paks /Game/Characters/T_Hair_D hair.dds
cargo doc --locked -p urtext-unreal --no-deps --open # the API reference
```

### Requirements

- Rust 1.89 or later, and a C compiler, which builds Zstandard.
- A 64-bit system. Every change is tested on Windows and Linux, on x86-64.
- If you distribute a program that links Urtext, it must be under the [GPL](#licence).

## What it reads

| | Unreal 4 | Unreal 5 | Tested on real files of |
| :--- | :--- | :--- | :--- |
| Paks, encrypted or not | 4.20 to 4.27 | 5.0 to 5.8 | 4.26, 5.8, and paks written by other tools |
| IoStore containers | 4.25 to 4.27 | 5.0 to 5.8 | 5.8, and containers written by other tools |
| Packages, properties and data tables | 4.20 to 4.27 | 5.0 to 5.8 | 4.26, 4.27, 5.4 to 5.6, 5.8 |
| 2D textures, every mip | 4.20 to 4.27 | 5.0 to 5.8 | 4.26, 5.4 to 5.6, 5.8 |
| Skeletal meshes, skeletons, morph targets | 4.26, 4.27 | 5.0 to 5.8 | 4.26, 5.8 |
| Static meshes | 4.26, 4.27 | 5.0 to 5.8 | 4.26, 5.5, 5.6, 5.8 |
| Materials and instances: parents, textures, switches | 4.26, 4.27 | 5.0 to 5.8 | 4.26, 5.6, 5.8 |
| Shader libraries, with the code of each shader | 4.26, 4.27 | 5.0 to 5.8 | 4.26; of 5.4, the list of shaders without their code |

Other versions are tested only on files the tests make. [CHECKED](docs/CHECKED.md) says what each reader was compared
with. Packages inside a container are read from 4.26 on. Compression can be Oodle (Kraken, Mermaid, Selkie, Leviathan),
LZ4, Zlib, Gzip or Zstandard.

Unity has begun: [`urtext-unity`](crates/unity/unity) opens the archives of Unity 5.3 to 6.6, and scrambled ones (`mhy1`)
with tables you supply. It reads serialized files of 5.5 to 6.4 by their type trees, but no meshes or textures yet.

It does not read:

- animations, sounds, virtual textures, and cube, array and volume textures;
- Nanite's own geometry: a Nanite mesh is marked as one and gives its fallback mesh;
- static meshes that the wind moves (SpeedTree), and the vertex colours of skeletal meshes;
- the shader maps inside an Unreal 5 material;
- an encrypted IoStore container that lists no paths;
- in a package without property names, an object whose class was made in the game's editor, or one that holds a struct
  whose binary format Urtext does not know;
- paks older than Unreal 4.20's (version 5) or after version 12, paks with a frozen index, IoStore tables after version
  9, Oodle's older codecs, and `.usmap` files compressed with Brotli.

It does not write paks, PNG or glTF. [CUE4Parse](https://github.com/FabianFG/CUE4Parse) reads more kinds of asset.
[repak](https://github.com/trumank/repak) writes paks, and [retoc](https://github.com/trumank/retoc) containers.

## Speed

Urtext and CUE4Parse read the same character files of one Unreal 4.26 game on the same machine. The table gives the time
and the most memory each used.

| Work | Threads | Urtext | CUE4Parse | Times faster |
| :--- | ---: | ---: | ---: | ---: |
| Open every pak | 16 | 188 ms, 259 MB | 659 ms, 927 MB | 3.5 |
| Extract the packages | 1 | 3.9 s, 120 MB | 6.9 s, 1,538 MB | 1.7 |
| Extract the packages | 16 | 407 ms, 309 MB | 1.1 s, 2,653 MB | 2.7 |
| Read every mip of the textures | 1 | 3.9 s, 111 MB | 7.9 s, 1,636 MB | 2.0 |
| Read every mip of the textures | 16 | 449 ms, 407 MB | 1.8 s, 7,233 MB | 4.1 |
| Decode every vertex of the meshes | 1 | 684 ms, 117 MB | 3.3 s, 1,979 MB | 4.8 |
| Decode every vertex of the meshes | 16 | 103 ms, 278 MB | 2.6 s, 3,887 MB | 25 |

The last row owes much to .NET's default garbage collector: with the server one, CUE4Parse decoded the meshes in 1.0 s,
about nine times Urtext's time. Except when opening, Urtext kept only these files' paths in memory, and CUE4Parse kept
every path. CUE4Parse used its managed Oodle decoder; it can also use Oodle's own library, which was not measured.
[BENCHMARKS](docs/BENCHMARKS.md) has the method, comparisons with repak, retoc and OodleSharp, and the commands to
measure a game of yours.

Cargo takes optimisation settings from your workspace, not from a dependency. If your tool is built for size, or runs in
debug, ask for speed in its dependencies:

```toml
[profile.release.package."*"] # or profile.dev
opt-level = 3
```

## Stability

Urtext is new. Until 1.0 its interface may change in any minor version, and the [changelog](CHANGELOG.md) says how to
move. It is not on crates.io.

## Contributing

Bug reports and fixes are welcome. Read [CONTRIBUTING](CONTRIBUTING.md) first, and [what belongs
here](docs/DESIGN.md#what-belongs-in-urtext) before a larger change. Report a security issue [in private](SECURITY.md).
[DESIGN](docs/DESIGN.md) explains the choices behind the code, and [CLAUDE](CLAUDE.md) has its layout and rules.

## Licence

[GPL-3.0-or-later](LICENSE). [NOTICES](NOTICES.md) lists the work Urtext derives from, and whose trademarks it names.
