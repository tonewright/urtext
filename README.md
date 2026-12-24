# Urtext

**Status:** partly built, 2026-12-24. Early and private: it reads Unreal Engine 4's paks and cooked packages; Unity's files come next, and its interface will change.

Urtext reads the files games ship, as their engine wrote them, without the engine. It is a set of small Rust crates: a
pak opened, a file taken out, a texture, mesh or material read into plain data. In music, an urtext is an edition that
gives a score as its composer wrote it.

It opens no network, ships no key and names no game: you hand it bytes and keys, and say how your game's engine departs
from the stock one.

```rust,no_run
use read_at::OnDisk;
use std::path::Path;
use urtext_packages::{Departures, Package, Payloads, Texture, Unprep};
use urtext_pak::{Extractor, Keys, Mounted, Pak};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let keys: Keys = [[0; 32]].into_iter().collect(); // your game's
    let source = OnDisk::open(Path::new("Game/Content/Paks/pakchunk0.pak"))?;
    let pak = Pak::open(&source, &keys, Default::default(), &|path: &str| path.contains("/Characters/"))?;
    let mut mounted = Mounted::default();
    mounted.mount(source, pak);

    let (mut extractor, mut unprep) = (Extractor::default(), Unprep::default());
    let (mut uasset, mut uexp, mut ubulk) = (Vec::new(), Vec::new(), Vec::new());
    for stem in mounted.stems() {
        mounted.read(&format!("{stem}.uasset"), &mut extractor, &mut uasset)?;
        mounted.read(&format!("{stem}.uexp"), &mut extractor, &mut uexp)?;
        let apart = mounted.read(&format!("{stem}.ubulk"), &mut extractor, &mut ubulk)?; // false where there is none
        let package = Package::read(&uasset, &Departures::STOCK)?;
        let Ok(Some(texture)) = Texture::read(&package, &uexp) else { continue }; // no texture, or one not read yet
        let payloads = Payloads { uexp: &uexp, ubulk: apart.then_some(&ubulk[..]), uptnl: None };
        if let Some(level) = texture.level(0, &payloads, &mut unprep)? {
            println!("{stem}: {} {}x{}, {} bytes", texture.format, texture.levels[0].width, texture.levels[0].height, level.len());
        }
    }
    Ok(())
}
```

## How fast it is

Measured beside CUE4Parse, the library FModel reads through: [BENCHMARKS](docs/BENCHMARKS.md) has how, and the program
for each side that anyone with a game can run.

## What it reads

| Crate | Reads |
| :--- | :--- |
| [`urtext-pak`](crates/unreal/pak) | Unreal's paks, versions 10 to 12: encrypted or not, stored or in Oodle's Kraken; a whole file or a range of it; several paks mounted over each other, patches and deletions included |
| [`urtext-packages`](crates/unreal/packages) | Packages cooked by Unreal 4.20 to 4.27: names, imports, exports, tagged properties, data tables; textures with every level, Oodle Texture's BC7Prep undone; skeletal meshes with their skeleton, sections, buffers and morph targets; materials and their instances; shader libraries |
| [`kraken`](crates/base/kraken), [`bc7prep`](crates/base/bc7prep), [`lz4-block`](crates/base/lz4-block) | The codecs, each on its own |

It has been run on one game's files, cooked by 4.26, and on files made for its tests; other versions are read by their
layout and unproven.

**What it does not read**, and CUE4Parse mostly does: IoStore (`.utoc`, `.ucas`), which most Unreal 5 games use; packages
without property names, which need a `.usmap`; paks before 10 or after 12; blocks in Zlib, Zstandard or LZ4, or in Oodle's
other codecs; static meshes, animation, sound and virtual textures. It writes nothing and exports no PNG or glTF. If you
need one of those today, use [CUE4Parse](https://github.com/FabianFG/CUE4Parse) from .NET, or
[repak](https://github.com/trumank/repak) and [retoc](https://github.com/trumank/retoc) from Rust.

A damaged or hostile file is refused, not trusted: every length is checked before it is used, and the tests run each
reader over thousands of spoilt files. It has not had a long fuzzing run yet.

Cargo takes a profile from the workspace being built, never from a dependency. A tool built for size or in debug should
ask for `opt-level = 3` for `kraken`, `bc7prep`, `lz4-block`, `aes`, `urtext-cursor`, `urtext-pak` and
`urtext-packages`.

## Build and try it

rustup installs the pinned toolchain. There is nothing else to fetch but a few crates.

```sh
cargo test --locked --workspace
cargo run --locked --release -p bench
```

## Find your way

- [CLAUDE.md](CLAUDE.md): the layers and the rules, for people and agents alike.
- [CONTRIBUTING.md](CONTRIBUTING.md): the checks to run and how a commit is written.
- [DECISIONS.md](DECISIONS.md): every doc, a line each. [DESIGN](docs/DESIGN.md) says where it is going.

## Licence

[GPL-3.0-or-later](LICENSE). What it derives from is in [NOTICES](NOTICES.md).
