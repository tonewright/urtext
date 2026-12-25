# Urtext

**Status:** partly built, 2026-12-25. Early and private: it reads Unreal's paks and IoStore containers, and the packages in them; Unity's files come later, and its interface will change.

Urtext reads the files games ship, as their engine wrote them, without the engine. It is a set of small Rust crates: a
pak opened, a file taken out, a texture, mesh or material read into plain data. In music, an urtext is an edition that
gives a score as its composer wrote it.

It opens no network, ships no key and names no game: you hand it bytes and keys, and say how your game's engine departs
from the stock one.

```rust,no_run
use read_at::OnDisk;
use std::path::Path;
use urtext_mounted::{Mounted, Reader};
use urtext_packages::{Departures, Package, Payloads, Texture, Unprep};
use urtext_pak::{Keys, Pak};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let keys: Keys = [[0; 32]].into_iter().collect(); // your game's
    let source = OnDisk::open(Path::new("Game/Content/Paks/pakchunk0.pak"))?;
    let pak = Pak::open(&source, &keys, Default::default(), &|path: &str| path.contains("/Characters/"))?;
    let mut mounted = Mounted::default();
    mounted.mount(source, pak);

    let (mut reader, mut unprep) = (Reader::default(), Unprep::default());
    let (mut uasset, mut uexp, mut ubulk) = (Vec::new(), Vec::new(), Vec::new());
    for stem in mounted.stems() {
        mounted.read(&format!("{stem}.uasset"), &mut reader, &mut uasset)?;
        mounted.read(&format!("{stem}.uexp"), &mut reader, &mut uexp)?;
        let apart = mounted.read(&format!("{stem}.ubulk"), &mut reader, &mut ubulk)?; // false where there is none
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

A container's package is one file, read by its path or by the number others import it by. It names what it imports by
hashes, which the engine's own objects and the headers of those other packages answer:

```rust
use urtext_cursor::Ranges;
use urtext_mounted::{ChunkId, Kind, Mounted, Reader};
use urtext_packages::{Departures, Package, PackageId, Reference, Refused, Scripts, Shared};

/// What the package at `path` imports: each object's package, name and class.
fn imports<S: read_at::ReadAt>(mounted: &Mounted<S>, path: &str) -> Result<Vec<Reference>, Refused> {
    let (mut reader, mut chunk) = (Reader::default(), Vec::new());
    mounted.chunk(&ChunkId::new(0, 0, Kind::ScriptObjects), &mut reader, &mut chunk)?; // from Unreal 5's global.utoc
    let scripts = Scripts::read(&chunk)?;
    let mut header = |id: PackageId| {
        let mut bytes = Vec::new();
        let Some(mut member) = mounted.chunk_member(&ChunkId::new(id.0, 0, Kind::Package), &mut reader) else { return Ok(None) };
        member.range(0, Package::STARTS, &mut bytes)?;
        let len = Package::header_len(&bytes)?;
        member.range(0, len as usize, &mut bytes)?;
        Ok::<_, Refused>(Some((bytes, mounted.imported(id, &mut reader)?)))
    };
    let Some((bytes, imported)) = header(PackageId::of(path))? else { return Ok(Vec::new()) };
    let mut package = Package::in_container(&bytes, Shared { scripts: Some(&scripts), imported: imported.as_deref() }, &Departures::STOCK)?;
    for id in package.unlinked() {
        let Some((bytes, _)) = header(id)? else { continue }; // a package of a container not mounted
        package.link(id, &Package::in_container(&bytes, Shared { scripts: Some(&scripts), imported: None }, &Departures::STOCK)?);
    }
    Ok(package.imports().collect())
}
```

A game that ships its packages without property names keeps them in its program; its players share them as a `.usmap` file,
which you bring:

```rust
use urtext_packages::{properties, Mappings, Package, Refused};

/// The properties of every object in `package`, whose bytes are `bytes`, by the game's `usmap`.
fn stated(package: Package, bytes: &[u8], usmap: &[u8]) -> Result<(), Refused> {
    let mappings = Mappings::read(usmap)?; // once a game
    let package = package.mapped(&mappings);
    for export in package.exports() {
        for property in properties(&package, export, bytes)? {
            println!("{}.{} = {:?}", package.spelled(export.name), property.name, property.value);
        }
    }
    Ok(())
}
```

## How fast it is

Beside [CUE4Parse](https://github.com/FabianFG/CUE4Parse), the library FModel reads through, over one game's character
files on one machine: the time each took, and the most memory it held.

| Work | Threads | Urtext | CUE4Parse |
| :--- | ---: | ---: | ---: |
| Open every pak's index | 16 | 191 ms, 256 MB | 639 ms, 925 MB |
| Extract the packages whole | 1 | 4.0 s, 277 MB | 9.4 s, 1,533 MB |
| Extract the packages whole | 16 | 416 ms, 459 MB | 1.1 s, 2,424 MB |
| Take every level of the textures out | 1 | 4.1 s, 278 MB | 8.2 s, 1,630 MB |
| Take every level of the textures out | 16 | 467 ms, 558 MB | 1.6 s, 5,985 MB |

That is 2 to 3.3 times faster, and 3 to 6 times faster where the files are not yet in the system's cache, in between a
quarter and a tenth of the memory. Both extracted the same bytes. CUE4Parse ran its managed Oodle decoder; Oodle's own,
which it can be given, was not timed. [BENCHMARKS](docs/BENCHMARKS.md) says how it was measured, what was not, and how
to run both sides over a game of yours.

## What it reads

| Crate | Reads |
| :--- | :--- |
| [`urtext-pak`](crates/unreal/pak) | Unreal's paks, versions 5 to 12, from Unreal 4.20 on: encrypted or not, stored or compressed; a whole file or a range of it |
| [`urtext-iostore`](crates/unreal/iostore) | IoStore containers (`.utoc`, `.ucas`), table versions 1 to 9, from Unreal 4.25 on: a chunk found by its path or its id, whole or a range of it, encrypted or not, from one `.ucas` or several |
| [`urtext-mounted`](crates/unreal/mounted) | Paks and containers mounted over each other, patches and deletions included, a file read by its path |
| [`urtext-packages`](crates/unreal/packages) | A container's packages from Unreal 4.26 to 5.8, and a pak's from 4.20 to 4.27: names, imports, exports, each one's class and bytes; any object's properties, whether its package keeps their names or not; data tables, and material instances; textures with every level, Oodle Texture's BC7Prep undone; skeletal meshes with their skeleton, sections, buffers and morph targets; static meshes, from Unreal 4.26 on, with their sections and buffers. From those Unreal 4 cooked, too: materials and shader libraries |
| [`urtext-mappings`](crates/unreal/mappings) | A game's `.usmap` file, versions 0 to 5, whole or packed by Oodle or in Zstandard: every class's properties and their types, and every enumeration's values |
| [`urtext-blocks`](crates/unreal/blocks) | The compressed blocks in them: Oodle's Kraken, Mermaid, Selkie and Leviathan, LZ4, Zlib, Gzip and Zstandard |
| [`kraken`](crates/base/kraken), [`bc7prep`](crates/base/bc7prep), [`lz4-block`](crates/base/lz4-block) | The codecs, each on its own; `kraken` holds the four of Oodle's |

It has been run on one game's files, cooked by 4.26, on files made for its tests, on eighteen packages of
Unreal 4.27 to 5.6, on the containers of Unreal 5.8 CUE4Parse keeps for its own tests, and on paks of versions 5 to 11 and
IoStore containers that [repak](https://github.com/trumank/repak) and [retoc](https://github.com/trumank/retoc) wrote or read alike. No other game's files have been tried.

**What it does not read**, and CUE4Parse mostly does: a master material, its shaders or a shader library Unreal 5 cooked,
and how far a morph target moves each vertex where its cook packed that for the graphics card; cube, array and volume
textures; a `.uasset` Unreal 5 cooked into a pak; in a package without property
names, an object of a class made in the game's editor, which its `.usmap` leaves out, or holding one of the structs the engine
writes its own way that are not known yet; what most of those hold, as a colour's or a vector's numbers; a `.usmap` packed
with Brotli; paks before 5 or after 12, and those with a frozen index; blocks in Oodle's
older codecs, LZNA and BitKnit among them; Nanite's clusters, so that a mesh Nanite draws gives the simpler one drawn in its
place, and says so; a tree SpeedTree's wind moves; animation, sound and virtual textures. It writes nothing and exports no PNG or glTF. If you
need one of those today, use [CUE4Parse](https://github.com/FabianFG/CUE4Parse) from .NET, or
[repak](https://github.com/trumank/repak) and [retoc](https://github.com/trumank/retoc) from Rust.

A damaged or hostile file is refused, not trusted: every length is checked before it is used, and the tests run each
reader over thousands of spoilt files. It has not had a long fuzzing run yet.

Cargo takes a profile from the workspace being built, never from a dependency. A tool built for size or in debug should
ask for `opt-level = 3` for `kraken`, `bc7prep`, `lz4-block`, `aes`, `zlib-rs`, `zstd-sys`,
`urtext-cursor`, `urtext-index`, `urtext-pak`, `urtext-iostore`, `urtext-mappings` and `urtext-packages`.

## Build and try it

rustup installs the pinned toolchain. A C compiler builds Zstandard, and a few crates are fetched, the two
its tests use from Metronome, a private repository still: git needs an account that reads it.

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
