# The bar for going public

**Status:** design, 2026-12-26. What must hold before Urtext is public, row by row; what is left of it is in [DESIGN](DESIGN.md#left-out).

Urtext goes public once it is exceptional, and its benchmarks show it superior. Every row must hold.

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
