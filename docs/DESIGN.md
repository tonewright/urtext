# Urtext

**Status:** partly built, 2026-12-26. Steps 1 and 2 of [the steps](#steps) are built. What Urtext is, what it decided and against what, how it gets to a second engine, and [the bar](#the-bar-for-going-public) it meets before it goes public.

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

6. **Paths are kept once.** A large game's index is mostly text. A pak keeps its paths end to end in one string, and
   what is mounted is a table of numbers into them ([BENCHMARKS](BENCHMARKS.md) has what it bought). Against a map from
   path to entry, the plain way.

7. **A Unity object is read by the game's own type trees, checked by hash** (for step 4). A tree is a file's own, that of
   another file of the same game with the same class and type hash, or one the caller hands over; one whose hash is not
   the object's is refused. Against a hand-written class per engine version, which breaks when a studio adds a field.

8. **The first Unity reader is tried on [`rabex`](https://crates.io/crates/rabex)**, which reads serialized files by type
   tree, its types kept inside our crate. A reader of our own replaces it where it falls short on speed, copies or
   formats.

9. **Zlib and Zstandard are read by [`zlib-rs`](https://crates.io/crates/zlib-rs) and Zstandard's own library**, Oodle's
   and LZ4 by ours, each named in `urtext-blocks` alone, so that one is replaced there and no reader learns of it. Both
   are open, tried for years on hostile files, and faster than what the other pak readers were timed with. Against
   decoders of our own: more to prove, for formats few large games ship. Against Zstandard in Rust, `ruzstd`: no C
   compiler needed, and slower than the bar allows.

10. **A pak and an IoStore container are two readers under one table of paths.** They share how an index is unlocked,
    what of it is kept and how a block is decoded (`urtext-index`, `urtext-blocks`), and `urtext-mounted` finds a file in
    either. Against one type for both: a container finds a chunk by its id, with no path at all, and a pak cannot.

11. **A container's table is kept as its file wrote it**, each entry decoded when it is asked for, and a chunk is found by
    the hash the engine wrote there. Against a map from id to place, which costs as much again and has to be built;
    where the engine wrote no hash, before version 4, the chunks' numbers are sorted by id, four bytes each.

12. **A container's package is linked by whoever mounts it.** Its header names what it imports by hashes that only the
    engine's own objects and the packages imported from can answer. `Package::unlinked` lists those packages and
    `Package::link` takes each once it is read, which a `Game` does when a package's objects are asked for, or its host
    by `Opened::link`; it keeps none of them. Against `urtext-packages` fetching them itself: it reads bytes and knows
    no file. An object named as the package it lies in, as most are, needs neither from 5.3 on, whose packages state the
    paths they import from: the name's hash says it.

13. **A header's layout is told by the header.** Six layouts from 4.26 to 5.8 differ in places no field states, and
    each gives itself away: by an offset where a count could never reach one, or by how much lies between its names
    and its hashes. A pak's package of Unreal 5 does by its lengths: each release is tried, and those whose names
    begin where the summary ends, and whose exports fill their map, are kept. A version the host gives is held to the
    same, and refused where it does not fit. Against asking the host for the engine's version, which it mostly cannot
    know, and which a wrong answer would read as another package.

14. **A property is read one way, however it is stated.** Four forms say what an object holds: Unreal 4's tags, two of
    Unreal 5's, and numbers that only the game's mappings can name. One reader frames them all, one type stands for a tag's
    and a mapping's, and one walk either builds a value or passes over it. Against a reader a form: each value's layout
    would be written four times.

15. **Where nothing says how long a value is, one not known refuses its object.** A tag states its value's length, so what
    this library cannot read is left unread, and what follows still reads. Without names nothing does, and a struct
    the engine writes its own way looks like any other. Those known to be written so are listed by name, with their layout
    or with none. Against reading on: every property after it would be another's bytes.

16. **Releases that share a version are told apart by what they wrote.** Unreal 5.2 and 5.3 share one, as 5.7 and 5.8
    do, and a container's package mostly states none, which leaves 5.4 beside 5.5 and 5.6 beside 5.7; a pak's without
    property names leaves 5.2 to 5.5 together, but for a table of payloads, which 5.5 writes in a form of its own. A
    texture's flag is one where no format's name and length come next; a level's buffers are a payload where the next
    number is one's; a morph target is of the form that ends where its object does, and refused where two forms do and
    differ. What differs with no such sign is refused as unsure, which a version its host or its mappings give
    settles. Against asking the host for the release: decision 13 says why not.

17. **A host depends on one crate, `urtext-unreal`**, and the others are its parts: `archives` sorts a folder's files,
    a `Game` is what is mounted with how it departs, a `Worker` is what one thread keeps, and a package is opened by its
    header, then loaded. Against the parts alone, as it was: our own tool, bench and first host had each written the same
    steps, which files a package lies in, which `.ucas` is whose, how imports are linked. Against one call that opens a
    folder: where files are, what thread opens them and whether they may be read now are the host's. The parts stay
    crates, so that each is replaced behind its own interface, and a tool that wants a codec, a pak or the engine's names
    alone takes that, without the rest.

18. **What lies in another file is read when it is asked for**, a range where less than half of the file is wanted, by a
    `Streams` of its own beside the package's header and objects, so that these stay readable while a level is held. It
    hands over the bytes of one place, and a texture or a mesh is read out of those. Against reading every file of a
    package at once: most who open a texture want its smallest levels, or none.

19. **A walk over properties borrows its names from the package; an asset read whole owns them.** An object can state
    hundreds of thousands of names, and a string for each was half the time of reading it. A material's or a skeleton's
    are few, and are kept past the package. Against owned strings everywhere, which are easier to keep, and against
    borrowing everywhere, which would need a worker for each material of a chain.

20. **What is read may gain a field.** Those types, and the enumerations of what is told apart, are
    `#[non_exhaustive]`: a host matches what it knows and says what it does with the rest. Departures, which a host
    states, are not, so a new one shows in every host that spells them all out.

21. **A shader library is one type, wherever its code lies.** A file keeps each shader after its list; an Unreal 5
    container keeps them in chunks, a group packed as one. The list is read by range as any file is, and the code
    through a `ShaderCode`, which a `Game` gives for either, so a host that could not reach a container's chunks does
    not compile. Neither form states its codec or how long a hash is: a block is told by the mark it begins with, and
    is LZ4's where it has none or does not decode as marked; the length is the one its arrays add up by, 20 bytes or,
    from 5.8 on, 8. Against a type for each: what a library is asked, which map a hash names and which shaders it
    holds, is the same, and a host would write its search twice.

22. **How far a morph target moves is lent, and says nothing of where it was kept.** A cook writes it whole with the
    target, packs it with the target, or packs it into its mesh's buffers for the graphics card alone; a host gives
    the buffers of the level it wants and gets one `Movement` a target whichever it was, decoded a batch at a time as
    it is walked, out of the file's own bytes. What could refuse it is asked before it is handed over, and refuses the
    walk rather than leave a target silently without. A vertex past the level's is no such fault where it is written
    whole, as an importer may leave one: it is left out. Against a list made for each target: a face holds hundreds,
    and most hosts want a few or copy them into a form of their own. Against asking the buffers for the packed ones
    apart: a host would learn three layouts to ask one thing.

## Steps

| Step | Lands | Gate |
| :--- | :--- | :--- |
| 1 | Overtone's readers of paks and packages standing alone, no game named in them | every file and texture of a real game's sample the same to the byte |
| 2 | What it costs, beside the reader most tools use | a benchmark anyone with a game can run |
| 3 | A trial of Unity's files on a second game: containers, the Oodle codecs it needs, objects by type tree | every object of the classes tried read to its exact length |
| 4 | `crates/unity`: bundles, then objects, by what the trial showed | the same, with textures and meshes compared with another reader's |
| 5 | What [the bar](#the-bar-for-going-public) still asks: containers, codecs, a fuzzer, a command-line tool, every public item documented with what it refuses | each row of the bar |
| 6 | The interface settled, a version, the repository public and Metronome, which its tests use, before it; crates.io | every row of the bar, then the owner's word |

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

- **The shader maps a material Unreal 5 cooked keeps**, whose frozen layout each release changes, and what a shader of its
  binds. A library finds a map by the hash the material's bytes hold (`maps_in`), as in Unreal 4;
  that has been tried on no game of Unreal 5.

- **An object of a class its package makes**, as a game's editor does, in a package without property names: the class says
  its own properties, in a form not read yet. And the structs the engine writes its own way that are listed as unread.
- **IoStore tables after version 9**, which Unreal 6 writes, and an encrypted container that lists no path, as nothing in
  it says whether a key is right.
- **Paks after version 12**.
- **Meshes of Unreal 4.20 to 4.25**: a static one is refused by its version, and a skeletal one reads only where it is
  laid out as 4.26's.

Outside it:

- **Paks before version 5**, which no engine from Unreal 4.20 on writes, and version 9's frozen index, which an engine
  writes only where a studio asks it to.
- **Nanite's clusters**: a static mesh says that Nanite draws it, and gives the levels drawn where Nanite does not run.
- **Animation, sound, virtual textures**, and shader maps kept in a material by an engine whose frozen
  layout nobody has stated.
- **An object followed from one package to the next.** A reference names a package as the game does (`/Game/…`), and what
  is mounted is found by its file's path; `urtext-names` turns the second into the first, not the first into the second.
- **Writing**, and exporting to PNG or glTF: a texture is given as the GPU reads it, a mesh as slices of its buffers.
