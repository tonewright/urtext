# Benchmarks

**Status:** record, 2026-12-26. Urtext's speed and memory beside other tools, how they were measured, how to repeat it, and what was not measured.

## Beside CUE4Parse

[CUE4Parse](https://github.com/FabianFG/CUE4Parse) is the library behind FModel, and the one most tools use. Both read
the character files of Wuthering Waves, an Unreal 4.26 game: one package in twelve, the same list for both. The
[README](../README.md#speed) has the times and memory with the files in the system's cache.

The first run after the cache was emptied, measured with an earlier version of Urtext:

| Work | Threads | Urtext | CUE4Parse | Times faster |
| :--- | ---: | ---: | ---: | ---: |
| Open every pak | 16 | 168 ms | 821 ms | 4.9 |
| Extract the packages | 1 | 5.5 s | 16.4 s | 3.0 |
| Extract the packages | 16 | 580 ms | 2.9 s | 4.9 |
| Read every mip of the textures | 1 | 4.6 s | 14.8 s | 3.2 |
| Read every mip of the textures | 16 | 516 ms | 3.2 s | 6.1 |

- **The output is the same.** Both gave the same digest over every extracted file, and over the positions, texture
  coordinates and indices of every mesh. The textures differ, and the fault is CUE4Parse's: a missing cast in its
  BC7Prep decoder damages some mips of about a third of the sampled textures. With the cast added to the same commit,
  the digests match.
- **Part of the lead is the Oodle decoder.** In an earlier measurement, extracting on one thread took CUE4Parse 2.4
  times as long as Urtext, and 1.5 times with Urtext's Kraken decoder inside it. The rest is copying and memory: Urtext
  reuses its buffers, and CUE4Parse returns a new array for each file.

### Method

- **Machine**: one desktop PC with a solid-state disk and Windows 11. Each program was pinned to the eight fast cores
  and their sixteen threads at high priority, one after the other, with the game closed. The PC was in ordinary use. The
  programs took turns, and in every row Urtext's slowest round was faster than CUE4Parse's fastest.
- **Versions**: Urtext of 2026-12-26, release profile, Rust 1.95; for the empty cache, of 2026-12-25. CUE4Parse at
  commit `158f7469`, release, .NET 10, with its default managed Oodle decoder and .NET's default garbage collector. It
  ran with its own setting for this game, `GAME_WutheringWaves`. With the server garbage collector, in one round on
  sixteen threads, extracting took 1.6 s and 2,215 MB, the textures 1.5 s and 4,290 MB, and the meshes 1.0 s and 2,620
  MB.
- **Work**: *open* reads and mounts the index of every pak. *Extract* reads the `.uasset`, `.uexp` and `.ubulk` of each
  package. *Textures* reads each package that holds a texture and every mip of it, with BC7Prep undone. *Meshes* reads
  each package that holds a skeletal or static mesh, and decodes the positions, texture coordinates, bone weights and
  indices of every LOD into numbers, as CUE4Parse always does when it loads a mesh. The rest differs: Urtext also turns
  tangents and normals into numbers, which CUE4Parse keeps packed. CUE4Parse also reads vertex colours, more index
  buffers and the tables that pick random triangles, which Urtext passes over. A program that uses Urtext can take the
  bytes as they are instead. Only *open* includes opening.
- **Figures**: the median of three rounds. A round is the median of four passes in one process, or five for *open*. With
  an empty cache, it is the median of three first passes. Compare within a row: another machine changes both columns.
  Except for *open*, Urtext kept only the paths of the character files in memory (`--under`), and CUE4Parse kept every
  path. With every path, Urtext would need about as much more as *open* shows.

## Run it again

You need a game's paks and its keys, and the .NET 10 SDK. Run Urtext's half, then CUE4Parse's over the list that the
first one wrote:

```sh
cargo run --release -p bench -- extract --keys keys.txt --under Characters/ --every 12 --threads 16 --list list.txt <folder of paks>
dotnet build tools/bench/cue4parse -c Release -o target/cue4parse -p:Cue4Parse=<full path of a checkout of CUE4Parse>
target/cue4parse/bench extract --game GAME_UE4_26 --keys keys.txt --threads 16 --list list.txt <folder of paks>
```

`open`, `textures` and `meshes` take the place of `extract`; each of the last two writes a list of its own. Run both
with `digest` first. Compare times only if the digests match, or if you know why they differ: textures packed with
BC7Prep differ until CUE4Parse has the [missing cast](#beside-cue4parse). If the game changed the engine's formats, add
the options that `cargo run -p bench -- help` lists, or keep them in a file and give it as `@game.txt`. The game
measured here needs all of the options for a modified engine; their values are not in the repository.

Without arguments, the bench times files it makes in memory. Use that for a before and after when you have no game.

## Paks, beside repak

[repak](https://github.com/trumank/repak) is the pak tool most used from Rust. Both read the same pak from memory:
version 11, written by repak, with 64 generated files of 4 MB. Each was pinned to one fast core at high priority. The
table gives the slowest and fastest of nine passes.

| Blocks in | Urtext | repak |
| :--- | ---: | ---: |
| Zlib | 1.05 to 1.09 GB/s | 0.50 to 0.51 GB/s |
| Zstandard | 1.40 to 1.50 GB/s | 0.80 to 0.91 GB/s |
| LZ4 | 2.42 to 2.50 GB/s | 1.52 to 1.69 GB/s |

Both returned every file unchanged from paks of versions 5 to 11, in every codec repak writes, encrypted and not. repak
was at commit `355b5f62`. Memory was not compared. Generated files compare the readers; they do not say how fast a
game's files are read.

## IoStore, beside retoc and CUE4Parse

[retoc](https://github.com/trumank/retoc) is the IoStore tool most used from Rust. Both read containers of 64 generated
files of 4 MB in blocks of 64 KB, from the system's cache, on one fast core. Both also opened a container of 200,000
files. The table gives the slowest and fastest of two rounds of nine passes.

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

## Oodle's codecs, beside OodleSharp

[OodleSharp](https://www.nuget.org/packages/OodleSharp) 0.0.1 is CUE4Parse's managed decoder. Both decoded the twelve
files of the Silesia corpus, 212 MB, packed by Oodle's own encoder in each codec, on one fast core at high priority. The
table gives the fastest round of each: the sum of each file's fastest pass.

| Codec | Urtext | OodleSharp | Times faster |
| :--- | ---: | ---: | ---: |
| Kraken | 1.21 GB/s | 0.78 GB/s | 1.5 |
| Mermaid | 2.49 GB/s | 2.00 GB/s | 1.2 |
| Selkie | 4.28 GB/s | 4.08 GB/s | 1.05 |
| Leviathan | 0.90 GB/s | 0.74 GB/s | 1.2 |

The PC was in ordinary use. Over twelve rounds in turns, Selkie ranged from level to 1.9 times faster. All 48 files
decoded to the originals in both, and in [oozextract](https://crates.io/crates/oozextract).

## Not measured

- **Oodle's own decoder**, a native library that CUE4Parse can use. It would make CUE4Parse faster, by an unknown
  amount.
- **FModel's window**, and exporting to PNG or glTF, which Urtext does not do.
- **Other games**, and any game's IoStore containers or paks in Mermaid, Selkie or Leviathan.
- **Meshes with an empty cache.**
- **Materials and other objects.** CUE4Parse reads more of each object than Urtext does, so the work is not the same.
- **A hard disk, and Linux.**

The programs that ran the comparisons with repak, retoc and OodleSharp are not in the repository.
