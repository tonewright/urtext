# Working in Urtext

**Status:** built, 2026-12-25. The rules of this repository, for people and agents alike.

Urtext reads the files games ship, as their engine wrote them, without the engine. It is a library for anyone who makes
a tool for a game's files; Overtone is its first user. It says what a file holds, never what a game means by it.

## Start with the subject

1. Look at the working tree, and leave what somebody else changed there alone.
2. Search [DECISIONS.md](DECISIONS.md) for the subject and read the docs it names. Whether a change is Urtext's at all
   is [BOUNDARIES](docs/BOUNDARIES.md); where Urtext is going is [DESIGN](docs/DESIGN.md); what it costs is
   [BENCHMARKS](docs/BENCHMARKS.md).
3. Find the code that already does what you need, and its tests.

## Layers

Crates lie in `crates/<layer>/<crate>`. A crate uses only its own layer and `base`; a dev-dependency may reach down,
since a test is not what ships.

| Layer | Holds |
| :--- | :--- |
| `base` | what is no engine's file: the codecs, and the source of bytes |
| `unreal` | Unreal Engine: how it names a thing, how it writes a number and a string, its paks and IoStore containers and what mounts them, its cooked packages, each made for tests, and `urtext-unreal`, the one crate a host depends on |

`tools` holds what is no library: the `urtext` program, made on `urtext-unreal` alone; the bench, which times the parts
as well; `given`, which gives both a game from a command line; and what checks the rest.

An engine is a folder, and one engine's crates never use another's. A crate of `base` has a plain name, which means the
same in any project (`kraken`), and depends on nothing. Every other is `urtext-<folder>` (`urtext-pak`), as its folder's
name alone says too little where a host lists it.

## Rules

- **Every byte is checked.** A file is untrusted: a length, a count or an offset is held against the bytes there are
  before it is used, and room is made only for what those bytes could fill. A malformed file is refused with what is
  wrong; it never panics, hangs or takes a machine's memory. A reader added or changed joins
  `tools/spoilt`, whose test spoils files at random and whose readers the fuzzer runs
  ([CONTRIBUTING](CONTRIBUTING.md#fuzzing)).
- **Never a guess.** A version, codec or layout not known is refused by name. A reader that is unsure says so.
- **No game in the code.** How a game departs from its engine is a field the caller sets, named for what differs; no
  code, test or comment names a game or a studio. A record of what was measured may.
- **No keys.** A key is bytes the caller hands over: never shipped, written down, printed, logged or guessed. No crate
  reads another process.
- **No effects.** A library crate opens no network, writes nothing, reads no setting or environment and logs nothing. It
  reads through the source its caller gives; `read-at`'s `OnDisk` is a file for a caller with none of its own.
- **Speed is stated, never claimed.** A change of what is read or how fast is measured before and after, the digests
  first ([BENCHMARKS](docs/BENCHMARKS.md)). Bytes are borrowed where they can be, buffers are kept from one file to the
  next, and nothing is copied to be tidy.
- **`unsafe` stays in `kraken` and the bench**, each block with what makes it sound beside it.
- **One subject, one implementation.** Find the existing one first. A replacement deletes the old one in the same change.
- **Small crates, small files.** A crate is one subject, at most 5,000 lines of code, its tests aside; a file at most 500,
  tests included. No crate, folder or file is called `util`, `common`, `helpers` or `misc`. No module cycles.
- **Few abstractions.** Write the plain thing, and cut an interface at the second example. Engines share none yet
  ([DESIGN](docs/DESIGN.md) decision 4).
- **Fix the cause where it lives.** A mitigation is called one.
- **Comments are for the public API**: one or two lines saying what an item does and what it refuses, never restating
  its signature. Private code and tests carry none, but for a hazard the code cannot state: a quirk of an engine, the
  cause of a past regression. History and reasons go in the commit message.
- **Every test earns its place.** One test a claim, named as the claim. Before adding one, find the test that covers it
  and extend that. No test asserts a time it measured, reads a game's files or leaves anything on the disk.
- **Every bug fixed leaves a case** that failed before it.
- **No game's file in the repository**, nor a piece of one: a case is made by `urtext-unreal-fixtures` or
  `kraken-fixtures`. No run's output, no machine's path, no player's name.
- **What a reader derives from is in [NOTICES](NOTICES.md)**, with its licence, in the change that brings it.
- **A character has no gender in our words**: say the character, its name or the body.
- **Words**: plain, short, present tense, for a reader who has not seen the code.
- **Never run `cargo fmt`.** The code is hand-formatted.
- **Dependencies are few and named once**, in the root manifest. A new one says in its commit what it saves.

`cargo test -p checks` runs the rules our repositories share, which are Metronome's. It holds the layers, the crates'
names, the sizes, the licence header, names that say nothing, a game named in the code, a key or a machine's path
anywhere, comments that point at another repository's records, and the docs' status, length, links and index. What is
over a ceiling today is listed in `tools/checks/over.txt`, and that list only shrinks.

## Working

- One feature or one defect at a time, whole with its tests and docs. The checks it passes and its commit are
  [CONTRIBUTING](CONTRIBUTING.md)'s.
- A game's files are read, never written, and never while that game runs.
- A substantial change is reviewed for code, architecture and performance by somebody who did not write it, once a first
  diff works; a small one in place. Its commit names only the reviews that took place.
- A choice that moves the interface or a layer is written in DESIGN in the same commit, with what it beat.
- Nothing is pushed and no repository is made public without the owner's word.

## Docs

- A **subject doc** says how one part works now, a **decision** records a choice and what it beat, a **record** is only
  added to. Each fact is stated once and linked from elsewhere; history is git's.
- A doc opens with `**Status:**`, one of built, partly built, design, superseded or record, a date and what it covers,
  under 300 characters. It has at most 24,000 characters of text outside code blocks and 200 lines, and a row in
  DECISIONS.
