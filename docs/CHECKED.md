# What was read alike

**Status:** record, 2026-12-26. What Urtext's readers of packages were compared with, over which files, what came out alike and what no file at hand could show. What reading costs is in [BENCHMARKS](BENCHMARKS.md).

*The game* is Wuthering Waves, an Unreal 4.26 game. retoc is [the IoStore tool](https://github.com/trumank/retoc), at
commit `885a8dae`; [CUE4Parse](https://github.com/FabianFG/CUE4Parse) is at `158f7469`. None of the programs that
compared them is in the repository.

| What | Beside | Over | What came out |
| :--- | :--- | :--- | :--- |
| Files taken out whole | CUE4Parse | the game's character files; 5.8's | one digest |
| Packages of containers | retoc | 4.27, 5.4 to 5.6; the game's, rewritten | alike |
| Properties, with names and without | each other | 5.8 | alike, 20 of 642 objects refused without |
| Vectors, colours, rotations and GUIDs | CUE4Parse | 5.8 | alike, every one |
| 2D textures | CUE4Parse | the game; 5.8 | alike, but where CUE4Parse's BC7Prep is wrong |
| Skeletal meshes, morph targets | CUE4Parse | 5.8 | alike |
| Static meshes | CUE4Parse | the game; 5.5, 5.6, 5.8 | alike |
| Shader libraries | each other | 5.4, as a file and as a chunk | the lists alike; no code of Unreal 5 was at hand |

## Container packages beside retoc

Eleven packages Unreal 4.27, 5.4, 5.5 and 5.6 cooked, which retoc keeps for its own tests in both forms, read the same
as their `.uasset`: every export's name, class, outer and bytes, and every import's package and name. Packages of the
game, which retoc rewrote for containers of 4.27, 5.0 and 5.1, did too; from 4.27's, every level of their textures
came out alike. The layouts of 5.2 and 5.3 were read from files made here alone. An installed game's global container
gave its script objects.

## Unreal 5's packages in paks

The ten packages Unreal 5.4, 5.5 and 5.6 cooked that retoc keeps as a `.uasset` and as a container does read the same
from both: every export's name, class, outer and bytes, the names of its properties, every level of the textures, and
what is refused, by 5.4's mappings. The imports are the same but for seven a container names by a hash alone. retoc
then wrote their headers again at each of the seven versions Unreal 5 was released at, with property names and
without, stating the version and not, 280 in all: each read, every export at its place. No package cooked by 5.0 to
5.3, 5.7 or 5.8 was at hand, nor one with property names; 5.8's longer imports, which retoc does not write, are read
from files made here alone. Of the game, what the tool shows of every character package is as it was to the byte.

## Materials and shader libraries of Unreal 5

A shader library Unreal 5.4 cooked, which retoc keeps as a file and as a container's chunk, lists the same from both:
every shader map by its hash, its shaders and their stages; the chunk of a second reads too. Both are lists alone, so
no shader's code of Unreal 5 has been decoded but what files made here hold, by Oodle, LZ4, Zlib, Zstandard and none.
That a hash is 8 bytes from 5.8 on is CUE4Parse's word. A master material 5.6 cooked gives the same from its two
forms: three parameters, each with the texture its name says, read by mappings written by hand from its bytes, as none
of 5.6 were at hand. Two of 5.8's, which CUE4Parse keeps, read by its own mappings, with property names and without:
one binds a texture and the other none, and an instance of the first names the same parameter and texture. Of the
game, every shader map and a sample of the shaders of each library read as they did, and so did every character's
material; a few once refused, as they leave an empty list of parameters out, read now.

## Properties with names and without

CUE4Parse keeps for its own tests the same packages cooked by Unreal 5.8 twice, with property names and without, and
the mappings that name them. 622 of 642 objects read the same both ways, enumerations' values compared by their last
word; the other 20 were refused without names, as their class or one of their structs is not known, and none read
otherwise. Of the packages retoc keeps, every object of 5.4's and 4.27's read by mappings of that engine, but for
those of a class their package makes. Over one package in twenty of the game, every material read as it did before
Unreal 5's forms were added, and every property but two kinds of struct once taken for empty, now left unread. Of 5.8's, every vector,
point, rotation, quaternion, colour, frame number and GUID both this and CUE4Parse give, some 950 numbers' structs and
660 GUIDs over the two cooks, is the same in both.

## Textures and meshes of Unreal 5

Every level of the 2D textures CUE4Parse keeps, cooked by 5.8 with property names and without, 28 of each, has the
same bytes as CUE4Parse reads, but for two virtual textures, which are refused; so do the skeletal mesh beside them,
at both its levels, its skeleton, sections, indices, positions and weights, and its morph target. The textures retoc
keeps, of 5.4, 5.5 and 5.6, read to their last level. No mesh cooked by 5.0 to 5.7 was at hand, nor a texture by 5.0
to 5.3: those are read from files made here alone. Of the game, one character mesh in six reads as it did before,
every vertex's weights with it.

## Morph targets packed for the graphics card

The mesh of 5.8 CUE4Parse keeps packs its one morph target for the graphics card, as a cook for a computer does. Both
cooks of it give the same two vertices; their movements reach the least and the greatest its buffers say the target
makes, to within half of the step they are packed in. It is that small: a target of several batches, a vertex's place
that takes bits, a level streamed apart, and vertex colours that differ, cloth, other weights or traced rays before
the packed movement are read from files made here alone, and so is every release before 5.8. So is a target that packs
its own movement, as 5.7 may, which was learnt from CUE4Parse; where its batches begin nobody has stated, and one that
says it begins elsewhere than those made here is left without. Of the game, every movement of every character mesh's
first level is the same to the bit as it was.

## Static meshes beside CUE4Parse

Of the game, one static mesh in four reads, at each of its levels, as CUE4Parse reads it: every section, index,
position, tangent, texture coordinate and colour, and every slot's material. In a few, a slot's name begins or ends in
a space or a new line, which CUE4Parse drops. All were read, each to the last byte of its object. Those CUE4Parse and
retoc keep for their tests, cooked by 5.5, 5.6 and 5.8, three of them drawn by Nanite, came out alike too. No static
mesh cooked by 4.27, 5.0 to 5.4 or 5.7 was at hand, nor one of Unreal 5 with a level streamed from a file apart, as
nearly all of the game's first levels are: those are read from files made here alone. A skeletal mesh's vertices are
read by the same code now, and those of the game's sampled read as they did.
