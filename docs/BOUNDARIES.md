# What is Urtext's

**Status:** built, 2026-12-25. What belongs in Urtext and what in its host, what each hands the other, and where a change is made.

## Where a change belongs

Urtext says how an engine stores a thing. What the thing is to a game, a mod or a tool is its host's.

| Change | Home |
| :--- | :--- |
| How a container lists, encrypts and packs its files, and how several mount over each other | Urtext, the engine's folder |
| A codec, or a rearrangement an encoder makes | Urtext, `base` |
| What a cooked object states: a texture's levels, a mesh's sections, a material's parameters | Urtext, the engine's folder |
| A way a game's engine differs from the stock one | Urtext: a field, and the code it turns on |
| Which game differs so | the host, which sets the field |
| Where a game is installed, which folders its paks lie in, listing them | the host |
| Keys: finding, asking for, storing or hiding them | the host |
| Which of a folder's files are paks and containers, which `.ucas` goes with which, and which mounts over which | Urtext, told their names |
| Which files a package lies in, and the headers of those it imports from | Urtext, read once the host asks for its objects, or to link it |
| Opening a file, holding it closed while a game runs, reading ahead | the host, behind `ReadAt` |
| Threads, and at what priority they run | the host: many read one `Game` at once, each with a `Worker` |
| What an asset means: a texture's role, a character's parts, a table's rows | the host |
| Writing PNG, glTF or a pak | nobody's here yet ([DESIGN](DESIGN.md), Left out) |

## What the host hands over

- **Bytes**, by `read_at::ReadAt`: as many as asked for, from an offset, or an error. The error's kind comes back in
  `Refused::Io`, so a host that holds a file back while a game runs knows its own refusal.
- **Keys**, 32 bytes each. Which one opens a container is Urtext's to try; one none opens is refused by the name its footer
  gives the key.
- **Mappings**: a game's `.usmap`, where its packages keep no property names. Which file is right for a game is the
  host's to know: one of another build reads as nonsense or is refused, and nothing in it says so. It names no package,
  so a class or a struct is found by its name alone. Where neither a container's package nor its departures state an
  engine, the file's is taken.
- **Departures**: `PakDepartures` for its paks, and `Departures` for its packages. The `STOCK` of each is the engine's
  own.
- **What to keep** of an index, a folder at a time. A tool that reads one folder need hold no path of the rest.

## Overtone

The readers of Unreal's files began in [Overtone](https://github.com/tonewright/overtone), a private repository for now,
at the commit [`SOURCE`](../SOURCE) names, and live here alone. It pins a commit of this repository. A change it needs
is made here first, tried there through the pin, and committed here before the pin moves.
