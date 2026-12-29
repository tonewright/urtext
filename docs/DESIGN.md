# Design

**Status:** built, 2026-12-28. What Urtext leaves to the program that uses it, and the choices behind its interface and its readers.

The name is a musical one: an urtext edition gives a score as its composer wrote it.

## What belongs in Urtext

Urtext knows how the engine stores a thing. The program that uses it, the *host*, knows what the thing is for.

| Urtext | The host |
| :--- | :--- |
| lists, decrypts and decompresses archives, and mounts several over each other | finds the installed game and its folders |
| tells archives from other files, and puts them in the engine's order | finds and opens the files, through [`ReadAt`](../crates/base/read-at), and decides when they may be read |
| tries each key it is given, and restores what a game scrambled by the tables it is given | finds, asks for, stores and hides keys and tables |
| reads a format that a game changed, when a field of `PakDepartures` or `Departures` says so | knows which game made that change |
| reads what an object states: a mesh's sections, a material's textures | knows what a texture or a part is for |
| can be read from many threads | starts the threads |
| says where a file of an archive may safely be written | writes the file, or a PNG, glTF or pak |

- **No list of games.** It would need a release for every new game, and could not read a game Urtext has never heard of.
- **Readers take bytes, not paths.** A host may have to keep files closed while a game runs, or read from memory in a
  test.
- **An engine gets its own crates.** Engines share the codecs, the reading of bytes and the reasons a file is refused.
  They share no trait for objects: an Unreal package is found by its path, a Unity object by a file and a number.

## Interface

**A host depends on one crate for each engine**, `urtext-unreal` or `urtext-unity`. Without `urtext-unreal`, each host
would repeat the same steps: which files make up a package, which `.ucas` belongs to which `.utoc`, how imports get
their names. The parts are separate crates, so that each can be replaced or used alone. No call opens a whole folder,
because only the host knows which threads to use and whether files may be opened now.

**The `urtext` program reads Unreal only.** It picks files by their paths, and a Unity game names most of its objects by
a file and a number alone.

**A package is opened, then loaded.** `Game::package` reads the header, which says whether the rest is worth reading.
`Opened::load` reads the objects. `Streams` reads pixels and vertices only when they are asked for, because most
programs that open a texture want its small mips or none.

**A Unity game is indexed one file at a time.** Unity names an object by a file and a number, and nothing in a game
lists them. So `Indexer::page` lists what one file holds, on whichever thread the host likes, and `Indexer::game` puts
the pages together. The host says which classes it wants listed, as a game has a hundred objects for each asset that
someone looks for. Every other object still opens by its file and number.

**A page is the unit of saving.** The host keeps each page's bytes beside the size and time of its file, and after an
update reads only the files that changed. One saved index for the whole game would have to be written anew each time.
The type trees are saved apart, as they belong to the game and not to one file.

**A page never depends on which thread was first.** An asset's name is read by a type tree, which may lie in a file that
is read later. A page therefore notes the kinds whose trees it lacked, and `Indexer::is_current` tells the host to read
that file again once the tree is known. A host that starts with the files outside the scrambled archives, where such
games keep their trees, reads almost none twice.

**Files of one name are all listed.** An update, or a game that packs a file twice, leaves several, and nothing in them
says which one the engine uses. The host puts them in order. `Game::follow` takes the last that holds the object, unless
the same archive has one, and says how many there were.

**A thread's `Worker` keeps the last files and archives it opened.** Many references lead to one file: a model to its
materials, and those to a few textures. Reading a file again for each would cost its size times the number of
references. It keeps 16 of each, and those of one game only: two versions of a game can number their files alike.

**The files of a game share a few open handles.** A system limits how many files a program may hold open, and a game can
have more. To open a file for each read took a third of the time to read a small asset. A host that must leave the files
closed between reads asks for none.

**Unreal's format and its classes are two crates.** [`urtext-packages`](../crates/unreal/packages) reads what any package
holds: names, references, objects and their properties. [`urtext-classes`](../crates/unreal/classes) reads what an
object of one class keeps after its properties, such as a mesh's sections, through a `Body` that the first gives it. A
reader of another class needs no change of the format.

**A reader takes an `Object`**, a reference to one object of a package, and returns `None` if it is of another class.
Taking a header and bytes separately would let a host pair one package with another's bytes.

**Unreal's properties borrow their names and texts from the package, and its assets own theirs.** One object can hold
hundreds of thousands of names, and a string for each took half the time of reading it. A material, a skeleton or an
animation is small, and is often kept after its package is closed.

**Unity's assets borrow from the object's bytes.** The names, indices and blend shapes of a mesh are most of it, and a
material has a few hundred names. A program that keeps an asset keeps the `Loaded` object it was read from.

**Types that a reader returns can gain fields**, so they are `#[non_exhaustive]`. `Departures`, which a host fills in,
is not: a new field then shows up in every host that lists them all. Nor is Unity's `Data`, as a host that fetches the
bytes itself must know every place they can lie in.

**Morph targets have one interface**, wherever the engine stored their movement: with the target, packed with the
target, or packed in the mesh's buffers for the GPU. They are decoded as they are iterated, because a face has hundreds
and most hosts want a few.

**An error says whose fault it is, in the same words for every engine.** `Refused::Unsupported` names a format that
Urtext does not read. `Refused::NoKey`, `NoLayouts`, `NoLayoutOf`, `Missing` and `Unsure` say what the host can still
give: a key, the layout of a type, another file, the engine's version. `Refused::Malformed` names a value that cannot be
right: the file is damaged, or the game changed the format.

## Reading

**Every file is untrusted.** Every value is checked before it is used, and each codec states the most that a block can
hold, so a false size cannot reserve memory. A package whose objects overlap is refused, because reading each of them
could cost its size many times over.

**An index stays small.** Most of a large game's index is text, so an archive's paths are kept in one string. Entries
stay as the file's bytes and are decoded when they are asked for. A map from path to entry would be simpler and use much
more memory.

The pages of a Unity game work in the same way. A page is one run of bytes, checked once when it is made or loaded, and
is saved as it is. File names would take most of its space, so it keeps a hash of each, and the name is compared when
the file is opened.

**The index reads ahead.** A game can have a million small archives one after another, and only the start of each is
read. On such a game, windows of 64 KB made a tenth of the calls to the system that reading each part alone did, and
read no more bytes.

**What overlaps is refused, and the rest is read in the order it is stored.** A small file can name the same large block
for every object or file in it, or go back and forth between two. Each step would then decode a whole block.

**Paks and IoStore containers have separate readers under one table of paths.** They share decryption, filtering and
decompression. One type for both would not fit: a container finds a chunk by its number, without a path, and a pak
cannot.

**A version is recognised from the file.** Container packages rarely state one, and some releases share a number: 5.2
with 5.3, and 5.7 with 5.8. Every layout that fits is tried, and a difference that only one release can have decides. If
none does, the reader fails with `Refused::Unsure`, and the host can state the version in `Departures::unstated`. An
Unreal 4 package in a pak that states no version needs it. Always asking the host is not enough: it often does not know,
and a wrong answer would read as a different package.

**One walk reads every way of storing properties**: Unreal 4's tags, two forms in Unreal 5, and packages without names.
A reader for each would repeat every value's layout four times. Where a tag states a value's length, an unknown value is
left unread and the next one still reads. Without a length the object is refused, because reading on would turn the
wrong bytes into values.

**A Unity object is read by its type tree, never by a layout written here.** Games change the engine's classes, and
their own files say how. Many files lack their trees, so `Trees` keeps those of a whole game: an object is read by the
tree of the same class and hash, and is refused if there is none. For an object of a script the script must be the same
too, as the engine does not make that hash from the tree alone.

**A layout that no file holds comes from the caller**, as text, and counts for one class and hash only. An update that
changes the class changes the hash, so its objects are then refused and not misread. The engine makes the hash from the
names, types, sizes, versions, padding and order of the fields, so Urtext computes it and says whether the two agree.
The hash does not cover which field lies in which. A layout that does not agree is still used, as the caller may know
the types and not each name. A page of the index notes the layouts it was read by, and is read again when others are
supplied. None is shipped: a layout that a game changed belongs to that game.

**A Unity object is checked whole, then read as it is asked for.** `Tree::object` passes over every byte once, so a
wrong tree or a damaged object is refused there, and no value read later can fail. Building every value first took
several times as long, and most programs want a few fields and the bytes of one long array.

**A Unity mesh is read by the version of its type.** The engine numbers the formats of vertices, and Unity 2019 gave the
numbers other meanings. It raised the version of `VertexData` with them, which the type tree states, so the reader goes
by that and not by the engine's name, which a game can strip. Another version is refused.

**A mesh does not name its bones; the scene does.** A mesh holds the CRC-32 of each bone's path from the root of its
model, and a renderer refers to the bones as objects of the scene. `Game::skeleton` reads the names of those and of the
joints above, and `Skeleton::joints_of` finds the bones of a mesh among them by their hashes. A path does not say which
joint is the model's root, so it takes the one below which the most bones are found. Many renderers name no mesh, as the
game sets it while it runs, and the hashes are then the only tie.

**One crate knows how ACL packs an animation.** Games of both engines use it, so [`urtext-motion`](../crates/reading/motion)
opens and plays its clips for the readers of both. It calls [Portamento](https://github.com/tonewright/portamento), and
another decoder would change that crate alone. The readers know only what each number moves.

**A Unity clip gives its numbers in the order of its tracks.** The engine splits them by how they are packed: by ACL,
where a game added it, then as cubics, as samples, and those that never change. `Player` puts them together, so that a
caller never learns which is which. A legacy clip, which has the author's own curves, gives its numbers in the same way.

**A bone that a clip leaves out is at zero, not at its place in the skeleton.** A clip states whether what it leaves out
is zero or what the skeleton has. Every clip of whole poses in the game says zero. They also store the place of nearly
every bone that is as in the skeleton, which would be needless otherwise. A clip that says the other is refused. An
additive clip leaves out what adds nothing.

**A pose is written by the skeleton's bones.** Unreal's clip numbers them, and Unity's has the hash of each path, as a mesh
does. A clip moves some of them and not the others, so the caller starts with the
skeleton's own pose, or for an additive clip with what adds nothing, and `Player::pose` writes over it. A loop is stored
without its last sample, as it is the first again. `Clip::samples` counts it, so that bones and curves have the same
number.

**Crunch's two forms are told apart by their tables.** Unity 2017.3 changed what Crunch writes but kept its head. The
original form codes the selectors with more symbols than Unity's form has, so the decoder refuses it by name, and
nothing asks which engine packed a texture.

**The large levels of a texture need not be read.** `Texture::without_largest` narrows a texture to its smaller levels,
and only their bytes are fetched. Crunch packs all levels together over the same palettes, so a packed texture is read
whole, but only the levels asked for are unpacked.

**A thread keeps the last 16 blocks it decoded a part of**, up to 4 MB or one larger block. The objects of one skeleton
lie in a few blocks by turns, and decoding a block anew for each took about five times as long. The next block takes the
place of those whose archive is closed, so a program that reads one archive after another keeps the blocks of one. A
small file can hold two blocks that are too large to be kept together, so `Game::skeleton` bounds what it decodes.

**An archive's layout is found by its length, not by the engine's version.** A Unity archive says in a flag that its
blocks are padded, but older engines meant encryption by the same flag, and games strip the engine's version. The
archive states its length, and only one layout adds up to it.

**Another form of archive fills in the same `Listing`.** Reading a file by range, keeping a block and checking what the
list states are then written once. A form that also changes the bytes of its blocks gives an `Unscramble`.

**Zlib, Zstandard and LZMA are other people's libraries**: [`zlib-rs`](https://crates.io/crates/zlib-rs), Zstandard's
own, and [`lzma-rust2`](https://crates.io/crates/lzma-rust2) without its `unsafe` code. The first two are fast and long
tested on hostile files. LZMA is rare in installed games, as the engine repacks downloads in LZ4. Oodle's codecs and LZ4
are decoded here. Only `urtext-blocks` calls the decoders, so one can be replaced without touching a reader.
