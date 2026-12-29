# What was checked on real files

**Status:** record, 2026-12-29. What each reader was compared with on real files, what only files made by the tests have tested, and what is not read.

*The game* is Wuthering Waves, an Unreal 4.26 game. *The Unity game* is Zenless Zone Zero, of Unity 2019.4. The other
files are the test files that [retoc](https://github.com/trumank/retoc) and
[CUE4Parse](https://github.com/FabianFG/CUE4Parse) keep in their repositories: retoc's are of Unreal 4.27, 5.4, 5.5 and
5.6, and CUE4Parse's of 5.8. Four Unity archives are test files of [UnityPy](https://github.com/K0lb3/UnityPy). The
[benchmarks](BENCHMARKS.md) repeat the comparisons of the game's files, textures and meshes, and in part those of the
Unity game's materials, meshes, textures and animations. The other programs are not in the repository.

| What | Compared with | Files | Result |
| :--- | :--- | :--- | :--- |
| Extracted files | CUE4Parse | the game, 5.8 | the same |
| Packages in containers | the same packages in paks | 4.27, 5.4 to 5.6, and the game's converted by retoc | the same, except seven imports that the container names only by a hash |
| Properties | the same objects with property names and without | 5.8 | 622 of 642 the same, 20 refused for a class or struct of unknown format |
| Vectors, colours, rotations, GUIDs | CUE4Parse | 5.8 | the same |
| Textures, every mip | CUE4Parse | the game, 5.8 | the same, except where [CUE4Parse's BC7Prep is wrong](BENCHMARKS.md#beside-cue4parse) |
| Skeletal meshes | CUE4Parse | one character package in twelve of the game | the same positions, texture coordinates and indices; tangents and weights not compared |
| Skeletal mesh, skeleton, morph target | CUE4Parse | one of 5.8 | the same |
| Static meshes | CUE4Parse | one in four of the game's, 5.5, 5.6, 5.8 | the same, but CUE4Parse removes spaces around a slot's name |
| Skeletons, and the bones, curves, events and length of animations | CUE4Parse | one package in forty of the game, 1,568 animations and 5,799 events | the same, except seven packages of which the game holds two versions, and the two programs took different ones |
| What montages play: slots, segments and sections | CUE4Parse | the same packages, 592 montages | the same, but CUE4Parse removes spaces around a section's name |
| Poses and curves, at every sample | CUE4Parse, with ACL 2.1.0 | those animations, 214 million numbers of poses and 2.1 million of curves | the same bits or the same rotation, except where a clip leaves a bone at zero. [CUE4Parse puts it at the skeleton's pose](DESIGN.md#reading) |
| Materials | the same material in its other form | one of 5.6, in a pak and in a container; two of 5.8, with property names and without | the same |
| Shader libraries | the same library in a pak and in a container | 5.4, the lists only | the same |
| Unity's serialized files: every value of every object | [rabex](https://crates.io/crates/rabex) 0.3.4 | five files of the Unity game that hold their type trees | the same |
| Serialized files of formats 17 to 22 | the same objects in format 21 | those five, rewritten by rabex | the same |
| Unity's archives of versions 6 to 8, uncompressed and LZ4 | the files packed | those five, packed by rabex | the same |
| An archive that is one LZMA block | the file packed | one of those five, packed by [liblzma](https://tukaani.org/xz/) | the same |
| Archives that the engine wrote, version 6, LZ4 and LZMA | rabex, and liblzma for LZMA | four of Unity 5.6 to 2018.4 | the same, and every object in them reads |
| Scrambled archives, packed in Oodle | [AnimeStudio](https://github.com/Escartem/AnimeStudio) | one file in sixty of the Unity game, and one in ten of its patch | the same |
| Names in the index, read from an object's first bytes | the same objects, read whole | one asset in twenty of the Unity game | the same |
| Objects whose files lack their type trees | the length each object should have | the same files, by the trees of those five | every one of a class that a tree was at hand for fits it |
| The hash of a type tree | the hash that the file states | every tree of that game without a script | the same |
| Supplied layouts of mesh filters, mesh renderers and skinned renderers | the length of each object, and what its references lead to | all of that game's; references, one object in forty | every object fits, and each reference that was found leads to an object of its class. Only that of mesh filters has the hash that the file states |
| Unity's meshes: vertices, indices, weights, bind poses, bones and blend shapes | AnimeStudio | 2,808 of that game, among them its characters | the same |
| Unity's textures: each level, its size and whether it is sRGB | AnimeStudio | 7,527 levels of the characters of that game | the same |
| Unity's materials: the shader, each texture with its scale and offset, each float and colour | AnimeStudio | 2,586 materials in 24 archives of that game, 633,436 properties | the same bits; it does not read the keywords or the queue |
| Unity's animations: every number at the start and the end | what the engine stores of both beside each clip | every clip of that game that the engine built and Urtext reads, 17 million tracks | the same bits |
| Unity's animations: moments between, of bones and curves | ACL 2.1.0 with the game's changes | 1,382 clips, 15.2 million numbers | the same bits, except the curves of ACL's first version 2.1 in five clips, which [that decoder reads wrongly](https://github.com/tonewright/portamento/blob/main/docs/DESIGN.md) |
| Unity's animations: the bones at every sample | AnimeStudio | 2,983 clips; of those with samples in another file, which it leaves out, the first sample | the same bits |
| What Unity's animations move | the names of that game's blend shapes, the paths of its models, and rotations of the same bones | one clip in eleven; 60 clips; the clips of one character's face | 998 in 1,000 shapes have a name; 48 clips find every bone, and 9 more than nine in ten; 73 in 100 angles, applied X, Y, Z as stated, are a rotation that the bone has in another clip, against 16 for the next best order |
| Textures packed by Crunch | texture2ddecoder, given each lower level as a file of its own | every level of one packed texture in eight of that game, 32,954 in all | the same pixels |
| Where the levels of a texture lie | the size of its pixels | every texture of that game | exact |
| Where the streams of a mesh's vertices lie | the size of the vertices | every mesh of that game | exact, but for one compressed mesh, which is refused |
| The bones found by their paths | the bones that the renderer names | the skinned renderers of that game that name a mesh, one in ten | the same for 98 in 100. The others lack bones in the scene, or have two of one path |

The game's morph targets, materials and shader libraries, and the vertex colours of its skeletal meshes, were read, but not
compared with another tool.

## Not tested on a real file

- Packages cooked by Unreal 4.20 to 4.25, 5.0 to 5.3 and 5.7. retoc rewrote the headers of other packages for 5.0 to 5.3
  and 5.7, and those read.
- Packages of 5.8 in paks, and Unreal 5 packages in paks with property names.
- Textures, skeletal meshes, materials and shader libraries of 4.27, static meshes of 4.27 and 5.4, skeletal meshes of
  5.4 to 5.6, materials of 5.4 and 5.5, and an Unreal 5 static mesh with a LOD in a separate file.
- Animations of 4.27, and one whose bones lie in a file of their own.
- Shader libraries of 5.5 to 5.8, and the shaders inside any Unreal 5 library.
- Morph targets packed for the GPU: one of two vertices, of 5.8, was the only one available. A target that packs its own
  movement, as 5.7 can, was not.
- Scrambled archives packed in LZ4.
- Textures and materials of Unity before 2019.
- Meshes, textures and materials of Unity 2020 and later, with them the keywords that 2021.2 stores one by one and the
  whole numbers of 2021, and a mesh with normals, tangents or colours in signed or integer formats.
- Textures in the formats `Rg8`, `Rg16`, `Rgb16`, `Bgra8`, `Abgr4`, `B5g6r5`, `Rgb9e5`, `R16Float`, `Rg16Float`,
  `Rg32Float`, `Rgba32Float` and `Bc5`, which that game has none of.
- Animation clips of Unity 2018 and of 2020 and later, and rotations in degrees in the orders XZY, YZX, YXZ and ZYX.
- Between its keys, a legacy clip of Unity, and a clip's streamed and dense numbers: no other tool at hand plays them.
- Unity's archives of versions 7 and 8 that the engine itself wrote.
- Unity's serialized files of formats 18 to 20 and 22 that the engine wrote.

## Not read

- Sounds, virtual textures, and cube, array and volume textures.
- Animations of Unreal 5 and of 4.25 and before, and those that the engine's own codecs packed. The game has a few hundred
  of these among tens of thousands.
- Of an animation, the pose that an additive one was made against, and its sync markers. `Object::properties` has both.
- Unity's meshes before 2019, compressed meshes, and the fifth and later bones of a vertex.
- Unity's animations that ACL 1.1 packed, or that ACL packed without what is as in the skeleton; those with curves of whole
  numbers (2022.1 on); and legacy ones with compressed rotations or a curve that goes back and forth. That game has a few of
  the first kind and of compressed rotations, and none of the others.
- What the engine makes of a humanoid's muscles. Their numbers are read.
- Of a Unity material, its tags, the passes it turns off and its lightmap flags; of a shader, its properties and
  programs.
- Unity's textures in the formats of phones (ETC, ASTC, PVRTC).
- Crunch's original form. That it is refused by name follows from how its decoders read it, and no real file was tried.
- Nanite's own geometry: a Nanite mesh is marked as one and gives its fallback mesh.
- Static meshes that the wind moves (SpeedTree).
- The shader maps inside an Unreal 5 material.
- An encrypted IoStore container that lists no paths.
- In a package without property names, an object whose class was made in the game's editor, or one that holds a struct
  whose binary format Urtext does not know.
- Paks older than Unreal 4.20's (version 5) or after version 12, paks with a frozen index, IoStore tables after version
  9, Oodle's older codecs, and `.usmap` files compressed with Brotli.
