# Design decisions

**Status:** partly built, 2026-12-26. The decisions behind Urtext's interface and readers, with the alternatives each one beat. Decisions 7 and 8, on Unity, are not built.

A game stores its art in its engine's own file formats. Reading them has meant using an application, or a library that
knows every game by name. Urtext is the part a tool needs: open a container, take a file out, and read an object into
plain data. The name is a musical one: an urtext edition gives a score as its composer wrote it.

What is still missing before the first release is in [BAR](BAR.md).

## Scope

1. **Urtext says how a thing is stored, never what it is for.** A rule about a game's content belongs to the program
   that uses Urtext, the host. A change to a game's content therefore never needs a change here
   ([BOUNDARIES](BOUNDARIES.md)).

2. **Readers take bytes, not paths.** They ask a `ReadAt` for a range, and a file, a buffer or the host's own type
   answers. A host may have to keep files closed while a game runs, read ahead, or read from memory in a test.

3. **A game's changes to its engine's formats are data.** Each change is a field the host sets, and its code sits beside
   the engine's own. The alternative, a list of games in the library, would need a new release for every game, and could
   not read a game Urtext has never heard of.

4. **Engines share no interface.** An Unreal package is found by its path and read by its class. A Unity object is found
   by a file and a number, and read by a tree of fields stored in the files. A trait over both could only list and read,
   and its caller would still have to know the engine. The engines share the codecs and `ReadAt`. An interface is added
   when a caller needs the same thing from both.

5. **Every file is untrusted.** Every reader checks before it uses a value, and the tests run it on thousands of damaged
   files. Each codec states the most a block can hold, so a false size cannot reserve memory. A package whose objects
   overlap is refused, because reading each in turn could cost its size many times over.

## Archives, and Unity's objects

6. **Paths are stored once.** Most of a large game's index is text. A pak keeps its paths in one string, and the mounted
   files are a table of numbers into it. A map from path to entry would be simpler and use much more memory.

7. **A Unity object is read by the game's own type trees, matched by hash.** The tree comes from the file itself, from
   another file of the same game with the same class and hash, or from the host. A tree with another hash is refused.
   The alternative, a hand-written reader for each class and engine version, breaks when a studio adds a field.

8. **The first Unity reader is built on [`rabex`](https://crates.io/crates/rabex)**, kept behind Urtext's own types. A
   reader of our own replaces it if it is too slow, copies too much or lacks a format.

9. **Zlib and Zstandard are decoded by [`zlib-rs`](https://crates.io/crates/zlib-rs) and Zstandard's own library**;
   Oodle and LZ4 by Urtext. Only `urtext-blocks` names a codec, so one can be replaced without touching a reader. Both
   libraries are open, fast and long tested on hostile files. Decoders of our own would be more to prove, for formats
   few large games use. `ruzstd` needs no C compiler, but is too slow for [the bar](BAR.md).

10. **Paks and IoStore containers have separate readers under one table of paths.** They share how an index is decrypted
    and filtered (`urtext-index`) and how a block is decoded (`urtext-blocks`), and `urtext-mounted` finds a file in
    either. One type for both would not fit: a container finds a chunk by its id, without a path, and a pak cannot.

11. **A container's table stays in memory as it is stored in the file.** Each entry is decoded when it is asked for, and
    a chunk is found through the engine's own hash table. Before version 4 there is no hash table, so the chunk numbers
    are sorted by id, at four bytes each. A map from id to position would take as much memory again, and time to build.

## Packages

12. **Whoever mounts a container links its packages.** A header there names its imports by hash, and only the engine's
    own objects and the imported packages can turn a hash into a name. `Header::unlinked` lists the packages still
    needed, and `Header::link` takes each one. `Game` does this when a package's objects are asked for; a host can do it
    earlier with `Opened::link`. `urtext-packages` does not fetch them itself, because it reads bytes and knows no
    files. From 5.3 on, most imports need no other package: the header states the path it imports from, and most objects
    have the name of their package, which the hash confirms.

13. **A header's layout is recognised from the header itself.** There are six layouts from 4.26 to 5.8, and no field
    says which one a file uses. Each can be told by an offset where a count could never be, or by the distance between
    the names and their hashes. For an Unreal 5 package in a pak, every release is tried, and those whose sections end
    where they should are kept. A version the host states is checked the same way. Asking the host for the version is
    not enough: it often does not know, and a wrong answer would read as a different package.

14. **One reader handles every way of storing properties.** There are four: Unreal 4's tags, two forms in Unreal 5, and
    packages without names that need the game's mappings. A tag's type and a mapping's type become one Rust type, and
    one walk either builds a value or skips it. A reader for each form would repeat every value's layout four times.

15. **An unknown value without a stated length refuses its object.** A tag states the length of its value, so an unknown
    value there is left unread and the next one still reads. Without tags nothing states a length. Structs that the
    engine writes in a binary format of their own are listed by name, with their layout if it is known. Reading on after
    an unknown one would turn the wrong bytes into values.

16. **Releases with the same version number are told apart by their contents.** Unreal 5.2 and 5.3 share a number, and
    so do 5.7 and 5.8. Most container packages state no version, which leaves 5.4 beside 5.5, and 5.6 beside 5.7.
    Packages in paks without property names leave 5.2 to 5.5 together, except that 5.5 writes its table of bulk data in
    its own form. Each reader then looks for a difference that only one release can have: for example, a morph target
    has the form that ends exactly where its object does. If two forms fit and disagree, the object is refused. If
    nothing could tell the releases apart, the reader fails with `Refused::Unsure`. A stated version settles both.

## Interface

17. **A host depends on one crate, `urtext-unreal`.** `archives` sorts a folder's files. A `Game` holds the mounted
    archives and how the game departs from the engine. A `Worker` holds one thread's buffers. A package is opened by its
    header, then loaded. The root has the types every host names, and the modules `files`, `assets`, `shaders` and
    `names` have the rest. Without this crate, each host would repeat the same steps: which files make up a package,
    which `.ucas` belongs to which `.utoc`, how imports are linked. One call that opens a folder would decide too much:
    the host knows where the files are, which threads to use and whether files may be opened now. The parts are separate
    crates, so that each can be replaced, and used alone.

18. **Bulk data is read when it is asked for.** `Streams` reads a texture's mips or a mesh's buffers from the package's
    other files, and only the range needed when that is less than half the file. It is separate from the package's
    header and objects, so they stay readable while a level is held. Most programs that open a texture want its small
    mips or none, so reading all of a package's files at once would be wasteful.

19. **Properties borrow their names from the package; assets own theirs.** One object can hold hundreds of thousands of
    names, and a string for each took half the time of reading it. A material or a skeleton has few names, and is often
    kept after its package is closed. If assets borrowed too, a host that follows a chain of materials would need a
    worker for each.

20. **Types that a reader returns can gain fields.** They are `#[non_exhaustive]`, as are the enums that say what kind
    of thing was found, so a host needs a default case. `Departures`, which a host fills in, is not: a new field then
    shows up in every host that lists them all.

21. **One type reads every shader library.** In a pak, the shaders follow the list in one file. In an Unreal 5 container
    they are in separate chunks, compressed in groups. The list is read by range like any file, and the shaders through
    `ShaderCode`, which `Game` provides for both. Neither form states its codec or the length of its hashes. The codec
    is recognised from a block's first bytes, or is LZ4 if they name none or decoding fails. The length of a hash is the
    one that makes the arrays add up: 20 bytes, or 8 from 5.8 on. Two types would make each host write its search twice.

22. **Morph target movement has one interface, wherever the engine stored it.** It can be written whole with the target,
    packed with the target, or packed in the mesh's buffers for the GPU. A host passes the buffers of the LOD it wants
    and gets one `Movement` for each target, decoded in batches from the file's bytes as it is iterated. Damaged data is
    refused before the first `Movement` is returned. Two cases are not errors. If a target's own packed batches begin
    where Urtext does not expect, its `moved` is `None`. In movement written whole, a vertex beyond the end of the LOD
    is skipped, because importers can leave one. A list for each target would be slower, as a face has hundreds and most
    hosts want a few. A separate call for the packed ones would make each host learn three formats.

23. **A reader takes an `Object`.** A `Header` says what a package holds. A `Package` is a header with the bytes of its
    objects. An `Object` is a reference to one of them, and `Texture::read` and the other readers return `None` for an
    object of another class. `Package::find` tries each object in turn, as most packages hold one asset. Taking a header
    and bytes separately would let a host pair one package with another's bytes. A method on `Object` for each asset
    would change that type with every new reader.

24. **Unsupported is not the same as damaged.** `Refused::Unsupported` names a format Urtext knows of and does not read.
    `Refused::Unmapped` names a class or struct that the mappings lack. `Refused::Layout` names a field whose value is
    impossible. A host can show the first two as they are, and suspect the file for the third. A container's packages
    are refused with `NoScripts` if the global container is not mounted, because only it names their classes. Objects
    without a class would be skipped by every reader without a word.

25. **Vectors, rotations and colours are one kind of value.** `Value::Numbers` holds a few numbers, each with its name,
    without a heap allocation, because one object can hold thousands. A variant for each struct would be a dozen that
    hold the same. A struct of properties would allocate a list for each.
