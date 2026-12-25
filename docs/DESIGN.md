# Urtext

**Status:** partly built, 2026-12-25. Steps 1 and 2 of [the steps](#steps) are built. What Urtext is, what it decided and against what, how it gets to a second engine, and [the bar](#the-bar-for-going-public) it meets before it goes public.

## What Urtext is

A game ships its art in its engine's own files. Reading them has meant an application, or a library with every game's
quirks and a runtime inside. Urtext is the part a tool needs: a container opened, a file taken out, an object read into
plain data, in a crate a tool can link.

Its readers cover what one real game needed first, and no more; the [README](../README.md#what-it-reads) lists it. In
music an urtext is an edition that gives a score as its composer wrote it.

## Decisions

1. **Urtext says how a thing is stored, never what it is for.** Every rule about a game's content stays with its host,
   so a change to a game's content never lands here ([BOUNDARIES](BOUNDARIES.md)).

2. **It takes bytes and keys.** Readers ask a `ReadAt` for a range; a file, a buffer or a host's own wrapper answers.
   Against paths: a host holds files back while a game runs, reads them ahead, or has them in memory in a test.

3. **How a game departs from its engine is data**, a field for each thing that differs, its code next to the engine's
   own. Against a list of games in the library: each new game would edit generic code, a studio's second game would
   repeat its first, and a tool could not read a game Urtext had not heard of.

4. **Engines share no interface.** An Unreal package is found by its path and read by its class. A Unity object is found
   by a file and a number, and read by a tree of fields the files carry. A trait over both would hold two verbs, list and
   read, and a caller would ask which engine it had anyway. They share codecs and the source of bytes. An interface is
   cut when a caller has needed the same thing of both.

5. **A file is untrusted.** Every reader checks before it uses, and is run over thousands of spoilt files in its tests.
   A pak's entry once named a size of four gigabytes that its hundred stored bytes could not hold, and the room was made
   for it; a codec now says the most a block could hold.

6. **Paths are kept once.** A large game's index is mostly text. A pak keeps its paths end to end in one string, and what is
   mounted is a table of numbers into them ([BENCHMARKS](BENCHMARKS.md) has what it bought). Against a map from path to entry, the plain way.

7. **A Unity object is read by the game's own type trees, checked by hash** (for step 4). A tree is a file's own, that of
   another file of the same game with the same class and type hash, or one the caller hands over; one whose hash is not
   the object's is refused. Against a hand-written class per engine version, which breaks when a studio adds a field.

8. **The first Unity reader is tried on [`rabex`](https://crates.io/crates/rabex)**, which reads serialized files by type
   tree, its types kept inside our crate. A reader of our own replaces it where it falls short on speed, copies or
   formats.

9. **Zlib and Zstandard are read by [`zlib-rs`](https://crates.io/crates/zlib-rs) and Zstandard's own library**, Kraken
   and LZ4 by ours. Both are open, tried for years on hostile files, and faster than what the other pak readers were timed with.
   Against decoders of our own: more to prove, for formats few large games ship. Against Zstandard in Rust, `ruzstd`:
   no C compiler needed, and slower than the bar allows.

10. **A pak and an IoStore container are two readers under one table of paths.** They share how an index is unlocked,
    what of it is kept and how a block is decoded (`urtext-index`, `urtext-blocks`), and `urtext-mounted` finds a file in
    either. Against one type for both: a container finds a chunk by its id, with no path at all, and a pak cannot.

11. **A container's table is kept as its file wrote it**, each entry decoded when it is asked for, and a chunk is found by
    the hash the engine wrote there. Against a map from id to place, which costs as much again and has to be built;
    where the engine wrote no hash, before version 4, the chunks' numbers are sorted by id, four bytes each.

12. **A container's package is linked by its host.** Its header names what it imports by hashes that only the engine's own
    objects and the packages imported from can answer. `Package::unlinked` lists those packages and `Package::link` takes
    each once the host has read it. Against a reader that fetches them itself: it would read files a host did not ask for,
    and keep a cache whose size only the host can judge. An object named as the package it lies in, as most are, needs
    neither from 5.3 on, whose packages state the paths they import from: the name's hash says it.

13. **A header's layout is told by the header.** Six layouts from 4.26 to 5.6 differ in places no field states, and each
    gives itself away: by an offset where a count could never reach one, or by how much lies between its names and its
    hashes. Against asking the host for the engine's version, which
    it mostly cannot know, and which a wrong answer would read as another package.

## Steps

| Step | Lands | Gate |
| :--- | :--- | :--- |
| 1 | Overtone's readers of paks and packages standing alone, no game named in them | every file and texture of a real game's sample the same to the byte |
| 2 | What it costs, beside the reader most tools use | a benchmark anyone with a game can run |
| 3 | A trial of Unity's files on a second game: containers, the Oodle codecs it needs, objects by type tree | every object of the classes tried read to its exact length |
| 4 | `crates/unity`: bundles, then objects, by what the trial showed | the same, with textures and meshes compared with another reader's |
| 5 | What [the bar](#the-bar-for-going-public) still asks: containers, codecs, static meshes, a fuzzer, a command-line tool, every public item documented with what it refuses | each row of the bar |
| 6 | The interface settled, a version, the repository public, crates.io | every row of the bar, then the owner's word |

Steps 3 and 4 do not hold up 5 and 6. A second engine may join after Urtext is public.

## The bar for going public

Agreed on 2026-12-25. Urtext goes public once it is exceptional, and its benchmarks show it superior. Every row must hold.

| Part | The bar |
| :--- | :--- |
| Speed | Opening, extracting, textures and meshes, on one thread and on every fast core, cached and not: Urtext's slowest round beats the quickest of each rival that does that work. CUE4Parse runs twice, with its own decoder and with Oodle's |
| Memory | The most held is less than each rival's in every one of those rows |
| Rivals | CUE4Parse for all of it, `repak` for paks, `retoc` and `unrealfs` for IoStore. Bare decoding beside Oodle's library is printed whoever wins |
| Right | Every file and level read has a rival's digest, or the difference is traced and shown to be the rival's fault |
| Containers | The paks and IoStore of Unreal 4.20 to the newest 5, with `.usmap` |
| Codecs | Zlib, Zstandard, LZ4, and Oodle's Kraken, Mermaid, Selkie and Leviathan |
| Assets | Textures, skeletal and static meshes, skeletons, materials |
| Games | Three, one for each way in: a stock Unreal 4 game in paks, a stock Unreal 5 one in IoStore, and one whose engine departs |
| Safe | A day of fuzzing on each reader ends with no crash, no room made past a stated bound and no new path found; Miri passes over `kraken`'s `unsafe` |
| Usable | A command-line tool, every public item documented, versions that keep their promise, tests on Windows and Linux, and the benchmark run again on a second machine |

*Superior* is said row by row, of work both readers do on the same files, and never of reach: CUE4Parse will still read
more games and kinds of asset. Unity, sound, animation, writing, export, Unreal 3 and Unreal 6 are outside the bar. A
Unity reader is marked early until it meets the same rows.

## Left out

Not read yet, and asked by the bar:

- **What the objects of a package Unreal 5 cooked hold**, a `.uasset` it cooked into a pak, and packages without
  property names, which need a mappings file (`.usmap`). They are what most Unreal 5 games need first.
- **IoStore tables after version 9**, which Unreal 6 writes, and an encrypted container that lists no path, as nothing in
  it says whether a key is right.
- **Paks after version 12**, and blocks in Oodle's Mermaid, Selkie and Leviathan.
- **Static meshes**, and **a command-line tool**. The benchmark is not one.

Outside it:

- **Paks before version 5**, which no engine from Unreal 4.20 on writes, and version 9's frozen index, which an engine
  writes only where a studio asks it to.
- **Animation, sound, virtual textures**, and shader maps kept in a material by an engine whose frozen
  layout nobody has stated.
- **An object followed from one package to the next.** A reference names a package as the game does (`/Game/…`), and what
  is mounted is found by its file's path; `urtext-names` turns the second into the first, not the first into the second.
- **Writing**, and exporting to PNG or glTF: a texture is given as the GPU reads it, a mesh as slices of its buffers.
