# Contributing to Urtext

**Status:** built, 2026-12-26. The checks a change passes and how its commit is written.

Read [the rules](CLAUDE.md) and [what is whose](docs/BOUNDARIES.md), then search [the index](DECISIONS.md) for the
subject. Keep one change on a branch. For two at once use a worktree, each with its own `target`:
`git worktree add -b <topic> ../urtext-<topic>`.

## Your first change

You need Rust, by rustup, and a C compiler. No game is needed: every file the tests read is made in memory.

```
cargo test --locked -p urtext-packages texture
cargo test --locked --workspace
cargo clippy --locked --workspace --all-targets -- -D warnings
```

Open a pull request with those green. A maintainer measures it over a real game, fuzzes it and adds the last trailer
where you cannot. The code is hand-formatted; `rustfmt.toml` keeps an editor from changing that.

## Checks

While working, run the narrow test: `cargo test --locked -p <crate> <words>`. Before a commit, all of these:

```
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
cargo doc --locked --workspace --no-deps
```

- **A change of what is read, or of its speed**, is measured over a real game's files, the digests and then the times
  ([BENCHMARKS](docs/BENCHMARKS.md)).
- **A change of dependencies** also runs `cargo deny --locked check licenses advisories sources bans`, and its commit
  says what the new one saves.

[The workflow](.github/workflows/check.yml) runs them all on Windows and Linux, and with the oldest Rust the README names.
[A weekly one](.github/workflows/weekly.yml) adds macOS, Miri and some minutes of fuzzing for each reader.

A maintainer who measures over a game lists its names in `local/unsaid.txt`, a line each, and `checks` refuses a source that
holds one.

## Fuzzing

`tools/spoilt` holds each reader as a function over any bytes, and `tools/fuzz` a fuzz target for each. A change to a
reader is fuzzed for some minutes before its commit. It needs Linux (WSL will do), a nightly and `cargo-fuzz`:

```
cargo run -p spoilt --example seeds -- tools/fuzz/corpus
cargo +nightly fuzz run --fuzz-dir tools/fuzz <reader> -- -malloc_limit_mb=600 -timeout=10
```

What it finds becomes a case in the reader's own tests, made by the fixtures; its corpus is not committed. Before a long
run, look at what the last one reached: `cargo run -p spoilt --example replay -- <reader> <corpus>` runs a corpus again
under coverage. A path no input reaches needs a seed, not more hours.

A change to `kraken`'s `unsafe` also runs its tests under Miri, some minutes: `cargo +nightly miri test -p kraken -- lz streams mermaid leviathan leftovers`.

## Commits

One commit holds one whole change with its tests and docs. Its subject is a Conventional Commit of at most 72
characters: `type(scope): what is now true`. The type is `feat`, `fix`, `perf`, `refactor`, `docs`, `test`, `build`,
`ci`, `chore` or `revert`; the scope is a crate without its `urtext-` or a doc's name, lowercased, and may be left out.
Never `!`.

The body says the cause, the numbers (a time before and after, where speed is the point), what is read otherwise and
why, and what was left out. Then the trailers:

| Trailer | On |
| :--- | :--- |
| `Release-note` | a `feat`, `fix` or `perf` a host would notice: one sentence of at most 140 characters, or `none` before the first release |
| `Issue`, `Regressed-by` | a change that answers one |
| `Reviewed` | every commit on `main`, last, by the maintainer who took it: the reviews that took place, and only those |

No attribution lines.

## Licence

A contribution is under [GPL-3.0-or-later](LICENSE). Code derived from elsewhere keeps its notices, and
[NOTICES](NOTICES.md) names the project, its licence and what was taken.
