# What was checked on real files

**Status:** record, 2026-12-26. What each reader of packages was compared with, the result, and what was tested only on files the tests make.

*The game* is Wuthering Waves, an Unreal 4.26 game. The other files are the test files that
[retoc](https://github.com/trumank/retoc) (commit `885a8dae`) and [CUE4Parse](https://github.com/FabianFG/CUE4Parse)
(commit `158f7469`) keep in their repositories: retoc's were cooked by Unreal 4.27, 5.4, 5.5 and 5.6, and CUE4Parse's by
5.8, with property names and without. The [benchmark](BENCHMARKS.md#run-it-again) compared the game's files, its
textures and one character package in twelve of its meshes. The other programs are not in the repository.

| What | Compared with | Files | Result |
| :--- | :--- | :--- | :--- |
| Extracted files | CUE4Parse | the game, 5.8 | the same digest |
| Packages in containers | the same packages as `.uasset` | 11 of 4.27 and 5.4 to 5.6; the game's, converted by retoc | the same |
| Unreal 5 packages in paks | the same packages in containers | 10 of 5.4 to 5.6 | the same |
| Properties | the same objects with property names and without | 5.8 | 622 of 642 the same, 20 refused |
| Vectors, colours, rotations, GUIDs | CUE4Parse | 5.8 | the same: about 950 structs and 660 GUIDs |
| 2D textures | CUE4Parse | the game | the same, except where [CUE4Parse's BC7Prep is wrong](BENCHMARKS.md#beside-cue4parse) |
| 2D textures | CUE4Parse | 5.8, 28 from each cook | the same; two virtual textures refused |
| Skeletal mesh, skeleton, morph target | CUE4Parse | 5.8, two LODs | the same |
| Skeletal and static meshes | CUE4Parse | those of one character package in twelve of the game | the same positions, texture coordinates and indices |
| Static meshes | CUE4Parse | one in four of the game; 5.5, 5.6 and 5.8, three with Nanite | the same |
| Materials | the same material in both forms | one of 5.6, two of 5.8 | the same |
| Shader libraries | the same library as a file and as a chunk | 5.4 | the same maps, shaders and stages |

## Details

- **Packages in containers**: every export's name, class, outer and bytes, and every import's package and name. retoc
  converted the game's packages into containers of 4.27, 5.0 and 5.1. The script objects of an installed game's global
  container also read.
- **Unreal 5 packages in paks**: also the property names, every mip of the textures, and what is refused, with 5.4's
  mappings. Seven imports differ, which the container names only by a hash. retoc also rewrote the headers at each of
  seven versions, with and without property names and a stated version: all 280 read, with every export in its place.
- **Properties**: the 20 objects refused without names hold a class or struct whose format is not known. Every object of
  the 4.27 and 5.4 packages reads with mappings of that engine, except those of a class made in their own package.
- **Static meshes**: every section, index, position, tangent, texture coordinate and colour, and each slot's material.
  In a few, a slot's name begins or ends with a space or a line break, which CUE4Parse removes.
- **Materials**: 5.6's was read with mappings written by hand from its bytes, because none were available.
- **The game's morph targets, materials and shader libraries, and the tangents and bone weights of its skeletal
  meshes,** were compared only with what earlier versions of Urtext read, not with another tool.
- **Morph targets packed for the GPU**: only one, of two vertices, was available. Its movements reach the minimum and
  maximum that its buffers state, within half a quantisation step.

## Tested only on files the tests make

The [README](../README.md#what-it-reads) lists the versions tested on real files. Of the others, and of what those files
lack:


- Packages cooked by 5.0 to 5.3 and 5.7: only headers that retoc rewrote for these versions were read. In paks, also
  packages of 5.8, and Unreal 5 packages with property names.
- Skeletal meshes of 5.0 to 5.7; textures of 5.0 to 5.3; static meshes of 4.27, 5.0 to 5.4 and 5.7.
- An Unreal 5 static mesh with a LOD in a separate file.
- The code inside an Unreal 5 shader library. The 5.4 files hold only the lists. That a hash is 8 bytes long from 5.8 on
  is taken from CUE4Parse.
- Morph targets packed for the GPU in more than one batch, in a separate file, before 5.8, or beside cloth, extra
  weights or ray tracing data. Also a target that packs its own movement, as 5.7 can: that format is taken from
  CUE4Parse. One whose batches begin where Urtext does not expect gives no movement.
