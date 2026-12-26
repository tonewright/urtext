# What belongs in Urtext

**Status:** built, 2026-12-26. What Urtext does, what the program using it (its host) does, and what the host provides.

Urtext knows how an engine stores a thing. The host knows what the thing means to a game, a mod or a tool.

| Task | Done by |
| :--- | :--- |
| Listing, decrypting and decompressing a container's files, and mounting several over each other | Urtext, in the engine's folder |
| Codecs, and undoing what an encoder rearranged | Urtext, in `base` |
| What an object states: a texture's mips, a mesh's sections, a material's parameters | Urtext, in the engine's folder |
| Reading a format that a game changed | Urtext: a field, and the code it turns on |
| Knowing which game made that change | the host, which sets the field |
| Finding an installed game and listing its folders | the host |
| Finding, asking for, storing and hiding keys | the host |
| Telling which files of a folder are archives, which `.ucas` belongs to which `.utoc`, and their mount order | Urtext, from the file names |
| Finding the files of a package, and the headers of the packages it imports | Urtext, when the host asks for its objects |
| Opening files, keeping them closed while a game runs, reading ahead | the host, through `ReadAt` |
| Threads and their priority | the host |
| What an asset means: a texture's role, a character's parts, the rows of a table | the host |
| Writing PNG, glTF or paks | not Urtext |

## What the host provides

- **Bytes**, through `read_at::ReadAt`: a range at an offset, or an error. `Refused::Io` returns the kind of that error,
  so a host that blocks reads while a game runs recognises its own error.
- **Keys**, 32 bytes each. Urtext tries each one. If none opens an archive, the error names the key the archive asks
  for.
- **Mappings**: the game's `.usmap` file, for packages without property names. Only the host can know which file is
  right: one from another build gives wrong values or an error. If neither the package nor `Departures` states an engine
  version, the version in the mappings is used.
- **Departures** from the engine's formats: `PakDepartures` for paks and `Departures` for packages. `STOCK` is the
  engine's own format.
- **A filter** for the index, asked once for each folder. A tool that reads one folder keeps only its paths in memory.
