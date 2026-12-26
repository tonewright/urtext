# What reading costs

**Status:** record, 2026-12-26. Urtext beside the other readers, CUE4Parse over one real game's files first: what was timed, how, how to run it again, and what was not measured. What was read alike is in [CHECKED](CHECKED.md).

## Urtext beside CUE4Parse

[CUE4Parse](https://github.com/FabianFG/CUE4Parse) is the library FModel reads through, and the one most tools use.
Both read the character files of Wuthering Waves, an Unreal 4.26 game: one package in twelve, the same list for each.

| Work | Threads | Urtext | CUE4Parse | Times faster |
| :--- | ---: | ---: | ---: | ---: |
| Open every pak's index | 16 | 191 ms | 639 ms | 3.3 |
| Extract the packages whole | 1 | 4.0 s | 9.4 s | 2.3 |
| Extract the packages whole | 16 | 416 ms | 1.1 s | 2.6 |
| Take every level of the textures out | 1 | 4.1 s | 8.2 s | 2.0 |
| Take every level of the textures out | 16 | 467 ms | 1.6 s | 3.3 |

The first run after the paks were dropped from the system's cache:

| Work | Threads | Urtext | CUE4Parse | Times faster |
| :--- | ---: | ---: | ---: | ---: |
| Open every pak's index | 16 | 168 ms | 821 ms | 4.9 |
| Extract the packages whole | 1 | 5.5 s | 16.4 s | 3.0 |
| Extract the packages whole | 16 | 580 ms | 2.9 s | 4.9 |
| Take every level of the textures out | 1 | 4.6 s | 14.8 s | 3.2 |
| Take every level of the textures out | 16 | 516 ms | 3.2 s | 6.1 |

The most memory each held:

| Work | Threads | Urtext | CUE4Parse |
| :--- | ---: | ---: | ---: |
| Open every pak's index | 16 | 256 MB | 925 MB |
| Extract the packages whole | 1 | 277 MB | 1,533 MB |
| Extract the packages whole | 16 | 459 MB | 2,424 MB |
| Take every level of the textures out | 1 | 278 MB | 1,630 MB |
| Take every level of the textures out | 16 | 558 MB | 5,985 MB |

- **The bytes are the same.** Both gave one digest over every extracted file. Over the textures they differ, and CUE4Parse
  is the one that is wrong: a missing cast in its BC7Prep decoder spoils some levels of about a third of the textures
  sampled. With the cast added, on the same commit, the digests met.
- **It is not one trick.** With Urtext's Kraken decoder plugged into CUE4Parse, extracting on one thread was still 1.5
  times slower than Urtext, so the decoder is about half of the lead there. The rest is copies and memory: Urtext keeps
  its buffers from one file to the next, where CUE4Parse's interface hands back a new array for each.

## Urtext beside itself

What one change bought, on the same game and machine, each figure the quickest pass of several while the machine was in
ordinary use.

| Work | Before | After |
| :--- | ---: | ---: |
| The properties of every object of one package in sixty, already read, one thread | 1,281 ms | 634 ms |
| Those of the class that states the most | 410 ms | 188 ms |
| List every package in the order they lie in | 676 ms | 179 ms |
| Open the character files of the game, one resolution of textures | 552 ms | 66 ms |
| The header of a made package of Unreal 4 in a pak: 80 names, 40 imports, 10 exports | 1.87 µs | 1.07 µs |
| Look through 1 MB of noise for the hashes of 60,000 made shader maps | 11.0 ms | 5.7 ms |
| Ask how far every morph target of the game's character meshes moves each vertex, and walk it, the packages read | 42 ms | 31 ms |

Names were strings of their own and are borrowed now; a struct's list grew as it was read and is given its room once,
and each struct was looked up by its name in a table of those the engine writes its own way. The order of the packages
took a search for each one's second file, which lies beside the first in the index. Each pak mounted searched every path
held for those it deletes, which are looked up now. A header's lists grew as they were read, and have their room at
once; that row is the median of 201 rounds. A shader map's hash was looked up in a table, and its first bits now say
where in their order it would be. A morph target's movement was copied to a list and is lent now, though it says how the
normal turns as well. The tool's `show` over the character files takes 7.3 s on sixteen threads and 34 s on one.

## Urtext beside repak

[repak](https://github.com/trumank/repak) is the pak tool most used from Rust. Both read a pak repak wrote, version 11, of
64 made files of 4 MB, from memory, pinned to one fast core at high priority; the slowest and quickest of nine passes.

| Blocks in | Urtext | repak |
| :--- | ---: | ---: |
| Zlib | 1.05 to 1.09 GB/s | 0.50 to 0.51 GB/s |
| Zstandard | 1.40 to 1.50 GB/s | 0.80 to 0.91 GB/s |
| LZ4 | 2.42 to 2.50 GB/s | 1.52 to 1.69 GB/s |

Over paks of versions 5 to 11, in every codec repak writes, encrypted and not, both gave back every file as it was. Made
files say how the readers compare, not how fast a game's are read. repak was at commit `355b5f62`; the program that ran both
is not in the repository yet, and memory was not compared.

## Urtext beside retoc and CUE4Parse over IoStore

[retoc](https://github.com/trumank/retoc) is the IoStore tool most used from Rust. Both read, from the system's cache and on
one fast core, containers of 64 made files of 4 MB in blocks of 64 KB, and opened one of 200,000 files; the slowest and
quickest of two rounds of nine passes.

| Work | Urtext | retoc |
| :--- | ---: | ---: |
| Read, stored | 2.85 to 6.04 GB/s | 1.38 to 2.67 GB/s |
| Read, Zlib | 1.44 to 1.67 GB/s | 0.38 to 0.80 GB/s |
| Read, Zstandard | 1.31 to 1.48 GB/s | 1.11 to 1.21 GB/s |
| Read, LZ4 | 2.18 to 2.34 GB/s | 1.83 to 1.91 GB/s |
| Open 200,000 files | 33 to 34 ms | 167 to 187 ms |

CUE4Parse extracted the 200,064 files of four such containers to the same digest, in 3.8 to 5.8 s and 417 MB where Urtext
took 1.3 to 1.6 s and 63 MB, neither held to one core.

Seven containers retoc wrote, table versions 2 to 8, came back right, and 42 made here, in Zlib, Zstandard and LZ4, encrypted
and not, read the same in both. No game's container was read, Oodle's blocks are read as a pak's are and were not compared,
and retoc refuses a chunk of no bytes at a container's start, so none was in them. retoc was at commit `885a8dae`; the
program that ran both is not in the repository yet.

## Oodle's codecs beside OodleSharp

[OodleSharp](https://www.nuget.org/packages/OodleSharp) 0.0.1 is the managed decoder CUE4Parse uses unless told of
another. Both decoded the twelve files of the Silesia corpus, 212 MB, each packed by Oodle's own encoder in each of its
four codecs, on one fast core at high priority: the sum of each file's quickest pass, the quickest round of each side.

| Codec | Urtext | OodleSharp | Times faster |
| :--- | ---: | ---: | ---: |
| Kraken | 1.21 GB/s | 0.78 GB/s | 1.5 |
| Mermaid | 2.49 GB/s | 2.00 GB/s | 1.2 |
| Selkie | 4.28 GB/s | 4.08 GB/s | 1.05 |
| Leviathan | 0.90 GB/s | 0.74 GB/s | 1.2 |

The machine was in ordinary use, so the quickest round is the fairest to both; taken in turns, Selkie was level to 1.9
times faster over twelve rounds, the level ones on a busy machine. All 48 came back as the file they were packed from,
in both, and in [oozextract](https://crates.io/crates/oozextract) too. No game that ships Mermaid, Selkie or Leviathan
in its paks was read, and Oodle's own decoder was not timed. The files are not in the repository, nor is the program
that ran both.

## How

- **The machine**: one desktop PC with a solid-state disk, Windows 11, each program pinned to the eight fast cores and
  their sixteen threads at high priority, one after the other, the game closed. The machine was in ordinary use:
  each pair waited for the other programs to leave it, and began with them using 9 to 35% of the processor, but for
  one of the three rounds of extracting on one thread, begun at 100%. The two texture rows from an emptied cache were
  timed again later, at 37 to 60% and one round at 100%, as the first time Urtext had read the textures while
  choosing them.
- **The builds**: Urtext at commit `52e0936`, its release profile, Rust 1.95; the two rows timed later at `90e43bd`.
  CUE4Parse at commit `158f7469`, release, .NET 10, with the managed Oodle decoder it uses unless told of another, and
  .NET's memory manager as it is by default. With its server memory manager, on sixteen threads, extracting took 1.1 s
  and 1,953 MB, and the textures 1.5 s and 3,276 MB.
- **The work**: *open* reads every pak's index and mounts them. *Extract* reads each package's `.uasset`, `.uexp` and
  `.ubulk` out whole. *Textures* reads each package that holds a texture and takes every level out as a graphics card
  reads it, BC7Prep undone. Opening is not in the times of the other two.
- **The figures**: the median of three rounds, each the median of four passes in one process, five for *open*; from an
  emptied cache, the median of three first passes. Compare within a row: another machine moves both columns.

## Run it again

It needs a game's paks and its keys, which you supply. Urtext's half, then CUE4Parse's over the list the first wrote:

```sh
cargo run --release -p bench -- extract --keys keys.txt --under Characters/ --every 12 --threads 16 --list list.txt <folder of paks>
dotnet build tools/bench/cue4parse -c Release -o target/cue4parse -p:Cue4Parse=<a checkout of CUE4Parse>
target/cue4parse/bench extract --game GAME_UE4_26 --keys keys.txt --threads 16 --list list.txt <folder of paks>
```

`digest` in place of `extract` prints what each side read, which is asked before any time is believed. A game whose
engine departs from the stock one takes the options `cargo run -p bench -- help` lists, or a file of them as
`@game.txt`; for this one they were all of them but `--mappings`.

With no arguments the bench times files it makes in memory, for a before and after of a change where no game is
installed.

## Not measured

- **Oodle's own decoder**, a native library CUE4Parse can be given: its reads would be faster, by how much is not known.
- **FModel's window**, which adds its own work, and exporting to PNG or glTF, which Urtext does not do.
- **Any other game**, engine version or container, but for the made ones. CUE4Parse reads many that Urtext refuses
  ([README](../README.md#what-it-reads)).
- **Meshes and materials**, as CUE4Parse builds every vertex where Urtext leaves slices: not the same work.
- **A hard disk, and Linux.**
