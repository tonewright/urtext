# Benchmarks

**Status:** record, 2026-12-28. Urtext's speed and memory beside other tools, how they were measured, and how to measure them again.

## Beside CUE4Parse

[CUE4Parse](https://github.com/FabianFG/CUE4Parse) is the library behind FModel, and the one most tools use. Both
programs read the same files: one in twelve of the packages in the character folder of Wuthering Waves, an Unreal 4.26
game. The table gives the time, and the most memory used.

| Work | Threads | Urtext | CUE4Parse | Times faster |
| :--- | ---: | ---: | ---: | ---: |
| Open | 16 | 188 ms, 259 MB | 659 ms, 927 MB | 3.5 |
| Extract | 1 | 3.9 s, 120 MB | 6.9 s, 1,538 MB | 1.7 |
| Extract | 16 | 407 ms, 309 MB | 1.1 s, 2,653 MB | 2.7 |
| Textures | 1 | 3.9 s, 111 MB | 7.9 s, 1,636 MB | 2.0 |
| Textures | 16 | 449 ms, 407 MB | 1.8 s, 7,233 MB | 4.1 |
| Meshes | 1 | 684 ms, 117 MB | 3.3 s, 1,979 MB | 4.8 |
| Meshes | 16 | 103 ms, 278 MB | 2.6 s, 3,887 MB | 25 |
| Animations | 1 | 374 ms, 88 MB | 7.9 s, 2,954 MB | 21 |
| Animations | 16 | 48 ms, 150 MB | 2.3 s, 3,359 MB | 47 |

| Work | What it includes |
| :--- | :--- |
| Open | reading and mounting the index of every pak |
| Extract | the `.uasset`, `.uexp` and `.ubulk` of each package |
| Textures | each package that holds a texture, and every mip of it |
| Meshes | each package that holds a skeletal or static mesh, and the positions, texture coordinates, bone weights and indices of every LOD as numbers |
| Animations | each package that holds an animation packed by ACL, and every bone and curve at every sample as numbers |

**The output is the same**, by digest, for every extracted file and for the positions, texture coordinates and indices
of every mesh. The textures differ through a fault of CUE4Parse's: a missing cast in its BC7Prep decoder damages some
mips of about a third of the textures. With the cast added, the digests match. [CHECKED](CHECKED.md) has the animations.

**Where the work differs:**

- For a mesh, Urtext also decodes tangents and normals, which CUE4Parse keeps packed. CUE4Parse also reads vertex
  colours, more index buffers and the tables that pick random triangles.
- CUE4Parse decodes animations with ACL's own C++, and reads the packages that name the codec again for each one.
- Except for *open*, Urtext kept only the character files' paths in memory, and CUE4Parse kept every path. With every
  path, Urtext would need about as much more as *open* shows.

**How it was measured:**

- One desktop PC with a solid-state disk and Windows 11, in ordinary use, with the game closed and its files in the
  system's cache. Each program was pinned to the eight fast cores at high priority, and the two took turns.
- Each figure is the median of three rounds, and a round the median of four passes, or of five for *open*. In every row
  Urtext's slowest round was faster than CUE4Parse's fastest.
- Urtext was built with Rust 1.95. CUE4Parse was at commit `158f7469`, on .NET 10, with its setting for this game,
  `GAME_WutheringWaves`, its managed Oodle decoder and .NET's default garbage collector. In one round with the server
  garbage collector, on sixteen threads, extracting took 1.6 s and 2,215 MB, the textures 1.5 s and 4,290 MB, the meshes
  1.0 s and 2,620 MB, and the animations 1.0 s and 3,871 MB.
- The animations were timed later, in five passes for Urtext and three for CUE4Parse, whose native part had ACL 2.1.0.

**Not measured:** Oodle's own decoder, which would make CUE4Parse faster; an empty disk cache; another game or machine;
Linux; and materials, of which CUE4Parse reads more. Without a game, `cargo run --release -p bench` times made files.

## Run it again

You need a game's paks and its keys, and the .NET 10 SDK. Run Urtext's half, then CUE4Parse's over the list that the
first one wrote:

```sh
cargo run --release -p bench -- extract --keys keys.txt --under Characters/ --every 12 --threads 16 --list list.txt <folder of paks>
dotnet build tools/bench/cue4parse -c Release -o target/cue4parse -p:Cue4Parse=<full path of a checkout of CUE4Parse>
target/cue4parse/bench extract --game GAME_UE4_26 --keys keys.txt --threads 16 --list list.txt <folder of paks>
```

`open`, `textures`, `meshes` and `animations` take the place of `extract`; each of the last three writes a list of its
own, and `animations` needs CUE4Parse's native part, built with ACL. Give `--game` the setting that CUE4Parse has for your
game. Run both with `digest` first. Compare times only if the digests match, or if you know why they differ. If the game
changed the engine's formats, add the options that `cargo run -p bench -- help` lists, or keep them in a file and give it
as `@game.txt`. The game measured here needs all of the options for a modified engine; their values are not here.

## Beside AnimeStudio

[AnimeStudio](https://github.com/Escartem/AnimeStudio) reads the assets of Unity games, also of those that scramble
their archives. Both programs read the same files: one in forty of those that hold the archives of Zenless Zone Zero, a
Unity 2019.4 game, with 2,256 materials, 3,476 meshes, 2,431 textures and 2,987 animations. The columns are as above.

| Work | Threads | Urtext | AnimeStudio | Times faster |
| :--- | ---: | ---: | ---: | ---: |
| Materials | 1 | 1.5 s, 23 MB | 13.8 s, 456 MB | 9.1 |
| Materials | 16 | 179 ms, 58 MB | 4.5 s, 12,531 MB | 25 |
| Meshes | 1 | 2.5 s, 26 MB | 16.3 s, 438 MB | 6.4 |
| Meshes | 16 | 216 ms, 113 MB | 2.8 s, 1,620 MB | 13 |
| Textures | 1 | 6.4 s, 64 MB | 18.4 s, 578 MB | 2.9 |
| Textures | 16 | 594 ms, 620 MB | 3.1 s, 12,543 MB | 5.2 |
| Animations | 1 | 1.4 s, 28 MB | 11.5 s, 431 MB | 8.1 |
| Animations | 16 | 177 ms, 114 MB | 3.1 s, 14,962 MB | 17 |

Each row opens the archives, finds the assets of its kind and reads them: every property of a material, every vertex,
index and blend shape of a mesh and every sample of an animation as numbers, and every level of a texture as the game
stores it, but the largest alone if Crunch packed it. **The output is the same**, by digest, for every material and
texture, the positions and indices of every mesh, and the bones of every animation whose samples both find.

**Where the work differs:** Urtext opens each file twice, to list its assets and to read them. Its threads share the
reading by the files inside the archives, and AnimeStudio's by whole files of the game. AnimeStudio has the game's type
trees built in. Urtext finds them in the game's files, which was done beforehand and is not in the times. Urtext also
reads the samples that most animations keep in another file, and all their curves. AnimeStudio leaves both out.

**How it was measured:** as beside CUE4Parse, on the same PC, but while other programs kept its processor busy.

- Each figure is the median of three rounds, or of seven for animations on sixteen threads, and a round the median of
  five passes, or of three for AnimeStudio. In every row Urtext's slowest pass was faster than AnimeStudio's fastest.
- AnimeStudio was at commit `76234e9f`, on .NET 10. Its own program reads on one thread, and the bench calls its library
  from sixteen, with the server garbage collector: with the default one it took 13 to 18 s. Its memory depends on when
  .NET collects it, and was from 1.6 to 15.9 GB.

To run it again, build AnimeStudio, and set `DOTNET_gcServer=1` for the server garbage collector:
```sh
cargo run --release -p bench -- unity meshes --tables tables.txt --trees trees.bin --under Blocks --every 40 --threads 16 --list list.txt <the game's data folder>
dotnet build tools/bench/animestudio -c Release -o target/animestudio -p:AnimeStudio=<full path of AnimeStudio's libraries>
target/animestudio/bench meshes --game ZZZ --threads 16 --passes 3 --list list.txt
```

`materials`, `textures`, `animations` and `digest` take the place of `meshes`. The first run finds the type trees, which
takes more memory, and writes them to `trees.bin`: take the memory from the next.

## Indexing a Unity game

All of Zenless Zone Zero, on sixteen threads of the same PC, with the files in the system's cache. The index lists every
texture, mesh, material, text, animation, sound, avatar, controller and sprite by name.

| Work | Time | Most memory |
| :--- | ---: | ---: |
| Read the index from the game's files | 6.1 to 6.4 s | 137 MB |
| Open it again from its saved form, one thread | 70 to 73 ms | |
| Open the file that an asset lies in, one thread | 0.2 ms | |

The times are the medians of two rounds of three passes, pinned as above. Only a scrambled game needs `--tables`.

```sh
cargo run --release -p bench -- index --tables tables.txt --threads 16 <the game's data folder>
```

## Beside other libraries

These compare the readers on generated or public files. They do not say how fast a game's files are read. Each program
was pinned to one fast core at high priority. The programs that ran them are not in the repository.

### Paks, beside repak

[repak](https://github.com/trumank/repak) is the pak tool most used from Rust. Both read the same pak from memory:
version 11, written by repak, with 64 generated files of 4 MB. The table gives the slowest and fastest of nine passes.

| Blocks in | Urtext | repak |
| :--- | ---: | ---: |
| Zlib | 1.05 to 1.09 GB/s | 0.50 to 0.51 GB/s |
| Zstandard | 1.40 to 1.50 GB/s | 0.80 to 0.91 GB/s |
| LZ4 | 2.42 to 2.50 GB/s | 1.52 to 1.69 GB/s |

Both returned every file unchanged from paks of versions 5 to 11, in every codec repak writes, encrypted and not. repak
was at commit `355b5f62`.

### IoStore, beside retoc

[retoc](https://github.com/trumank/retoc) is the IoStore tool most used from Rust. Both read containers of 64 generated
files of 4 MB in blocks of 64 KB, from the system's cache. Both also opened a container of 200,000 files. The table
gives the slowest and fastest of two rounds of nine passes.

| Work | Urtext | retoc |
| :--- | ---: | ---: |
| Read, stored | 2.85 to 6.04 GB/s | 1.38 to 2.67 GB/s |
| Read, Zlib | 1.44 to 1.67 GB/s | 0.38 to 0.80 GB/s |
| Read, Zstandard | 1.31 to 1.48 GB/s | 1.11 to 1.21 GB/s |
| Read, LZ4 | 2.18 to 2.34 GB/s | 1.83 to 1.91 GB/s |
| Open 200,000 files | 33 to 34 ms | 167 to 187 ms |

CUE4Parse extracted the 200,064 files of four such containers to the same digest. It took 3.8 to 5.8 s and 417 MB;
Urtext took 1.3 to 1.6 s and 63 MB. Neither was held to one core.

Urtext read seven containers written by retoc, of table versions 2 to 8, without a fault. Both read the same from 42
that the tests made, in Zlib, Zstandard and LZ4, encrypted and not. retoc was at commit `885a8dae`.

### Oodle's codecs, beside OodleSharp

[OodleSharp](https://www.nuget.org/packages/OodleSharp) 0.0.1 is CUE4Parse's managed decoder. Both decoded the twelve
files of the Silesia corpus, 212 MB, packed by Oodle's own encoder in each codec. The table gives the fastest round of
each: the sum of each file's fastest pass.

| Codec | Urtext | OodleSharp | Times faster |
| :--- | ---: | ---: | ---: |
| Kraken | 1.21 GB/s | 0.78 GB/s | 1.5 |
| Mermaid | 2.49 GB/s | 2.00 GB/s | 1.2 |
| Selkie | 4.28 GB/s | 4.08 GB/s | 1.05 |
| Leviathan | 0.90 GB/s | 0.74 GB/s | 1.2 |

Over twelve rounds, Selkie ranged from level to 1.9 times faster. All 48 files decoded to the originals in both, and in
[oozextract](https://crates.io/crates/oozextract).

### Crunch, beside texture2ddecoder

[texture2ddecoder](https://crates.io/crates/texture2ddecoder) 0.1.2 decodes packed textures to pixels. Both decoded the
first level of 80 textures of a Unity 2019.4 game, 44 MB of BC1 and BC3 blocks, on one core. The time it takes for the
pixels alone, given the blocks, is not counted. The table gives the range over three runs.

| Work | Urtext | texture2ddecoder | Times faster |
| :--- | ---: | ---: | ---: |
| Unpack to blocks | 81 to 90 ms | 202 to 212 ms | 2.2 to 2.6 |
