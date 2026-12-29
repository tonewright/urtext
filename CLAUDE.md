# Working in Urtext

The rules of this repository, for people and agents alike. [CONTRIBUTING](CONTRIBUTING.md) has the commands to run and
the commit format.

Before you change something:

1. Look at the working tree, and leave other people's changes alone.
2. Read [DESIGN](docs/DESIGN.md). It says whether a change belongs in Urtext at all, and why the interface is as it is.
3. Find the code that already does what you need, and its tests.

## Layers

Crates lie in `crates/<layer>/<crate>`. A crate depends only on its own layer and those above it in the table, and never
on another engine's; a dev-dependency may also use a later layer.

| Layer | Holds |
| :--- | :--- |
| `base` | the codecs, and `read-at`, the source of bytes. A crate here has a plain name (`kraken`) and depends on no other |
| `reading` | what the readers of every engine share: a cursor over bytes, the reasons a file is not read, one entry to the codecs, one to the decoder of animations, and the fixtures that all tests share. A crate here or in an engine's layer is named `urtext-<folder>` |
| `unreal` | Unreal Engine: names, numbers and strings, paks, IoStore containers, mounting, cooked packages, the classes of the objects in them, the fixtures that make each for tests, and `urtext-unreal`, the one crate a host depends on |
| `unity` | Unity: archives, scrambled ones too, type trees, serialized files, assets read from their fields, the fixtures that make each for tests, and `urtext-unity`, the index of a game and the one crate a host depends on |

Each engine has a layer of its own, after `reading`. `tools` holds what is not a library: the `urtext` program, built on
`urtext-unreal` alone; `bench`; `given`, which reads the options that both share; `spoilt` and `fuzz`,
which run every reader on damaged files; and `checks`. `given` opens an Unreal game; only `bench` opens a Unity one.

## Rules

**Reading files**

- **Check every byte.** A length, count or offset is compared with the bytes available before it is used, and memory is
  reserved only for what those bytes could fill. A damaged file gives an error that says what is wrong. It never causes
  a panic, a hang or unbounded memory. Every reader has a function in `tools/spoilt`.
- **Never guess.** An unknown version, codec or layout gives an error that names it.
- **Name no game** or studio in code, tests or comments. A change a game made to a format is a field named for what
  differs. Records of measurements may name a game.
- **Keys come from the caller**, and so do the tables that a game scrambles its files by, and the layouts that its files
  lack. They are never shipped, and a key or a table is never written down, printed, logged or guessed. No crate reads another process.
- **A library has no side effects.** It opens no network connection, writes nothing, logs nothing, and reads no setting
  or environment variable. It reads through the source its caller gives.
- **Measure speed.** A change to what is read or how fast is measured before and after, the digests first
  ([BENCHMARKS](docs/BENCHMARKS.md#run-it-again)). Borrow bytes where possible and reuse buffers between files.
- **`unsafe` is allowed in `kraken` and `bench` only**, and each block says why it is sound.

**Code**

- **One implementation of each thing.** Find the existing one first. A replacement deletes the old one.
- **Small crates, small files.** A crate has one subject and at most 5,000 lines of code without its tests; a file at
  most 500, tests included. No `util`, `common`, `helpers` or `misc`. No module cycles.
- **Few abstractions.** Write the plain code first, and add an interface at the second use.
- **Fix the cause where it is.** If a change only hides a problem, say so.
- **Few dependencies**, each named once in the root manifest. A commit that adds one says what it saves.
- **Comments document the public API**: what an item does and when it fails, never its signature again. Private code and
  tests have none, except for a hazard, a fact of the file format that the code cannot show, or
  [what a number means](AGENTS.md#numbers-in-code).
- **Never run `cargo fmt`.** The code is formatted by hand.

**Tests**

- **One test for each claim**, named as the claim. Extend the test that covers the subject before you add another.
- **A fixed bug leaves a test** that failed before the fix.
- **No test measures time, reads a game's files or leaves a file on the disk.** The `-fixtures` crates make files in
  memory. No part of a game's file is in the repository.

**Docs**

- **Each fact is in one place**, and other docs link to it. A reader who has not seen the code must understand it. Use
  plain, short sentences in the present tense. A character is never "her" or "him".
- A doc says what is true now. History belongs in commit messages.
- A doc in `docs/` opens with `**Status:**` (built, partly built, design, superseded or record), a date and what it
  covers, in under 300 characters, and has a row in DECISIONS. A choice that changes the interface or a layer goes into
  DESIGN in the same commit.
- Code or knowledge taken from another project goes into [NOTICES](NOTICES.md), with its licence, in the same commit.

`cargo test --manifest-path tools/checks/Cargo.toml` enforces the layers, names, sizes, licence headers, banned words, keys,
machine paths, links and the form of the docs, with [Metronome](https://github.com/tonewright/metronome). It is a workspace
of its own. `tools/checks/over.txt` lists what is over a limit today, and that list only shrinks.

## Working

- One feature or one defect at a time.
- Read a game's files, never write them, and never while the game runs.
- Someone who did not write it reviews a large change for correctness, architecture and speed. A small one is reviewed
  in place.
- An agent does not push, and makes no repository public, without the maintainer's approval.
