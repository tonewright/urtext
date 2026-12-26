# Urtext

Urtext is a Rust library that reads the files of games made with Unreal Engine 4.20 to 5.8: paks, IoStore containers,
and the textures, meshes, materials and properties inside them. It does not need the engine.

It is early: the interface may change before 1.0, and there is no release on crates.io yet.

- **One dependency.** A tool links [`urtext-unreal`](crates/unreal/unreal), or runs the [`urtext`
  program](#the-command-line-tool).
- **Fast.** On one Unreal 4.26 game it took [a third to a half of the time](#speed) of CUE4Parse, the library behind
  FModel, and less than a third of the memory.
- **Safe on damaged files.** Every length is checked before it is used, and every reader is fuzzed. A bad file gives an
  error that says what is wrong with it.
- **No guesses.** A version or format it does not know gives an error that names it.
- **No game built in.** Where a game changed the engine's formats, you set a field that says how. Urtext ships no keys,
  opens no network connection and reads no running game.

## Use it

```toml
[dependencies]
urtext-unreal = { git = "https://github.com/tonewright/urtext" }
```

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

Any number of threads can read one `Game`, each with its own `Worker`. Three complete programs are in
[examples](crates/unreal/unreal/examples):

| Example | What it does |
| :--- | :--- |
| [`texture`](crates/unreal/unreal/examples/texture.rs) | writes a texture to a DDS file |
| [`mesh`](crates/unreal/unreal/examples/mesh.rs) | writes a skeletal or static mesh to an OBJ file |
| [`properties`](crates/unreal/unreal/examples/properties.rs) | prints the properties of every object, on every core |

From a checkout, `URTEXT_KEYS` gives an example its keys, separated by spaces, and `URTEXT_USMAP` the path of a
`.usmap`:

```sh
cargo run --release -p urtext-unreal --example texture -- <folder of paks> /Game/Characters/T_Hair_D hair.dds
```

Some games ship packages without property names. These need the game's `.usmap` file, which its players make and share:
`game.with_mappings(Mappings::read(&bytes)?)`.

## The command-line tool

```sh
cargo install --locked --git https://github.com/tonewright/urtext urtext
urtext list --keys keys.txt Game/Content/Paks
urtext extract --to out --under /Characters/ --keys keys.txt Game/Content/Paks
urtext show --under /Characters/ --mappings game.usmap --keys keys.txt Game/Content/Paks
```

`show` prints one line of JSON for each package: its imports, its objects and their properties, and a summary of each
texture, material and mesh. `urtext help` lists the options. You can keep options in a file and give it as `@game.txt`.
Git Bash rewrites an argument that begins with `/`: write `Characters/`, or set `MSYS_NO_PATHCONV=1`.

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

It does not read:

- animations, sounds, virtual textures, and cube, array and volume textures;
- Nanite's own geometry: a Nanite mesh is marked as one and gives its fallback mesh;
- the shader maps inside an Unreal 5 material;
- in a package without property names, an object whose class was made in the game's editor, or one that holds a struct
  whose binary format Urtext does not know;
- paks older than Unreal 4.20's (version 5) or after version 12, paks with a frozen index, IoStore tables after version
  9, Oodle's older codecs, and `.usmap` files compressed with Brotli.

It does not write paks, PNG or glTF. [CUE4Parse](https://github.com/FabianFG/CUE4Parse) reads more kinds of asset, from
.NET. [repak](https://github.com/trumank/repak) and [retoc](https://github.com/trumank/retoc) write paks and IoStore
containers, from Rust.

## Speed

Urtext and CUE4Parse read the same character files of one Unreal 4.26 game on the same machine. The table gives the time
and the most memory each used.

| Work | Threads | Urtext | CUE4Parse |
| :--- | ---: | ---: | ---: |
| Open every pak | 16 | 191 ms, 256 MB | 639 ms, 925 MB |
| Extract the packages | 1 | 4.0 s, 277 MB | 9.4 s, 1,533 MB |
| Extract the packages | 16 | 416 ms, 459 MB | 1.1 s, 2,424 MB |
| Read every mip of the textures | 1 | 4.1 s, 278 MB | 8.2 s, 1,630 MB |
| Read every mip of the textures | 16 | 467 ms, 558 MB | 1.6 s, 5,985 MB |

CUE4Parse used its managed Oodle decoder. It can also use Oodle's own library, which was not measured.
[BENCHMARKS](docs/BENCHMARKS.md) has the method, more comparisons, and the commands to measure a game of yours.

Cargo takes optimisation settings from your workspace, not from a dependency. If your tool is built for size, or runs in
debug, ask for speed in its dependencies:

```toml
[profile.release.package."*"] # or profile.dev
opt-level = 3
```

## Requirements

- Rust 1.89 or later, and a C compiler, which builds Zstandard.
- A 64-bit system. Every change is tested on Windows and Linux, on x86-64.
- A program that links Urtext must be distributed under the [GPL](#licence).

## More

- [CONTRIBUTING](CONTRIBUTING.md): how to make a change.
- [CLAUDE](CLAUDE.md): how the crates are arranged, and the rules of the code.
- [DECISIONS](DECISIONS.md): the index of the docs.
- [CHANGELOG](CHANGELOG.md), and [SECURITY](SECURITY.md) to report a vulnerability.

## Licence

[GPL-3.0-or-later](LICENSE). [NOTICES](NOTICES.md) lists the work Urtext derives from. Unreal Engine and Oodle are
trademarks of Epic Games, which has no part in Urtext.
