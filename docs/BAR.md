# The bar for version 1.0

**Status:** design, 2026-12-26. What must be true before version 1.0, and what is missing today.

Every row must hold.

| Part | The bar |
| :--- | :--- |
| Speed | Opening, extracting, textures and meshes, on one thread and on every fast core, with a full and an empty disk cache: Urtext's slowest round is faster than the fastest round of every other tool that does that work. CUE4Parse is timed with its own Oodle decoder and with Oodle's library |
| Memory | Peak memory is lower than every other tool's in each of those rows |
| Compared with | CUE4Parse for all of it, `repak` for paks, `retoc` and `unrealfs` for IoStore. Decoding alone is also compared with Oodle's library, and that result is published whoever wins |
| Correctness | Every file and mip has the same digest as another tool's, or the difference is traced to a fault in the other tool |
| Containers | Paks and IoStore from Unreal 4.20 to the newest 5, with `.usmap` files |
| Codecs | Zlib, Zstandard, LZ4, and Oodle's Kraken, Mermaid, Selkie and Leviathan |
| Assets | Textures, skeletal and static meshes, skeletons, materials |
| Games | Three: an Unreal 4 game in paks, an Unreal 5 game in IoStore, and a game that changed the engine's formats |
| Safety | A day of fuzzing for each reader finds no crash, no unbounded memory and no new code path. Miri passes over the `unsafe` code in `kraken` |
| Usability | A command-line tool, documentation for every public item, stable versions, tests on Windows and Linux, and the benchmark repeated on a second machine |

Speed is claimed one row at a time, for work both tools do on the same files. CUE4Parse supports more games and more
kinds of asset. Unity, sound, animation, writing, export, Unreal 3 and Unreal 6 are outside the bar.

## What is missing

- **Assets**: the shader maps inside an Unreal 5 material; objects whose class was made in the editor, in packages
  without property names; meshes from 4.20 to 4.25, where a static mesh is refused and a skeletal mesh reads only if it
  has 4.26's layout; and the [structs](../README.md#what-it-reads) whose binary format is not known.
- **Containers**: an encrypted IoStore container that lists no paths, because nothing in it shows whether a key is
  right.
- **Games**: only one real game has been read, a 4.26 game that changed the formats.
- **Correctness**: the game's morph targets, materials and shader libraries, and the tangents and bone weights of its
  skeletal meshes, have not been compared with another tool.
- **Speed**: meshes with an empty cache, Oodle's library, `unrealfs` and a second machine have not been timed, and
  memory was not compared with `repak`'s.
- **Safety**: fuzzing has run for minutes on each reader, not a day.

## Then

Urtext is public, and a version is made, before every row holds: the README says what was tested, and the interface may
still change. Unity's reader follows: first a trial on a real game, where every object must read to its exact length,
then `crates/unity`, compared with another reader as Unreal's was. It is marked early until it meets this bar.
