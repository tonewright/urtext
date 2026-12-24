# Urtext

**Status:** partly built, 2026-12-24. Steps 1 and 2 of [the steps](#steps) are built. What Urtext is, how it is laid out, what it decided and against what, and how it gets to a second engine.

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

## Steps

| Step | Lands | Gate |
| :--- | :--- | :--- |
| 1 | Overtone's readers of paks and packages standing alone, no game named in them | every file and texture of a real game's sample the same to the byte |
| 2 | What it costs, beside the reader most tools use | a benchmark anyone with a game can run |
| 3 | A trial of Unity's files on a second game: containers, the Oodle codecs it needs, objects by type tree | every object of the classes tried read to its exact length |
| 4 | `crates/unity`: bundles, then objects, by what the trial showed | the same, with textures and meshes compared with another reader's |
| 5 | A fuzzer over every reader; every public item documented with what it refuses | a night of it without a crash |
| 6 | The interface settled, a version, crates.io | the owner's word |

## Left out

- **IoStore** (`.utoc`, `.ucas`), the container of most Unreal 5 games, and packages without property names, which need a
  mappings file (`.usmap`). They are what most other Unreal games would need first, and wait for a caller that has one.
- **Paks before version 10 or after 12**, and blocks in Zlib, Zstandard or LZ4.
- **Static meshes, animation, sound, virtual textures**, and shader maps kept in a material by an engine whose frozen
  layout nobody has stated.
- **An object followed from one package to the next.** A reference names a package as the game does (`/Game/…`), and what
  is mounted is found by its file's path; `urtext-names` turns the second into the first, not the first into the second.
- **Writing**, and exporting to PNG or glTF: a texture is given as the GPU reads it, a mesh as slices of its buffers.
- **A command-line tool.** The benchmark is not one.
