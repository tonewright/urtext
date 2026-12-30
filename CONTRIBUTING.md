# Contributing to Urtext

You need Rust, installed with rustup, and a C compiler. You do not need a game: the tests make every file they read in
memory. Read [the rules](CLAUDE.md) first, and [what belongs in Urtext](docs/DESIGN.md#what-belongs-in-urtext).

For a read error, give the engine version and the output of `urtext version`. For Unreal, specify
pak or IoStore and include the relevant `urtext show` error. Describe what another reader returns.
Omit keys and game files.

## Checks

While you work, run the tests of one crate: `cargo test --locked -p urtext-classes texture`. Before you open a pull
request, run all four:

```
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
cargo test --locked --manifest-path tools/checks/Cargo.toml
cargo doc --locked --workspace --no-deps
```

If you changed a dependency, also run `cargo deny --locked check licenses advisories sources bans`.

[The workflow](.github/workflows/check.yml) runs these on Windows and Linux, and builds with the oldest Rust the README
names. [A weekly one](.github/workflows/weekly.yml) adds macOS, Miri and 15 minutes of fuzzing for each reader.

A change to what is read, or to its speed, is also [measured on a real game](docs/BENCHMARKS.md#run-it-again). If you
have none, a maintainer does this. List the names of the games you use in `local/unsaid.txt`, one on each line: git
ignores that file, and the test in `tools/checks` fails if a source holds one of them.

## Fuzzing

`tools/spoilt` has a function for each reader that takes any bytes, and `tools/fuzz` has a fuzz target for each. Fuzz a
reader you changed for some minutes. This needs Linux or WSL, a nightly toolchain and `cargo-fuzz`. If you cannot run
it, say so in the pull request, and a maintainer will.

```
cargo run -p spoilt --example seeds -- tools/fuzz/corpus
cargo +nightly fuzz run --target x86_64-unknown-linux-gnu --fuzz-dir tools/fuzz <reader> -- -malloc_limit_mb=600 -timeout=10
```

Turn what it finds into a test of that reader, with a file made by the fixtures. Do not commit the corpus. Before a long
run, check what the last one reached: `cargo run -p spoilt --example replay -- <reader> <corpus>` runs a corpus again,
for use with a coverage tool. If no input reaches a path, add a seed for it.

After a change to the `unsafe` code in `kraken`, run Miri, which takes some minutes. `rustup +nightly component add miri
rust-src` installs it.

```
cargo +nightly miri test -p kraken -- lz streams mermaid leviathan leftovers
```

## Commits

One commit holds one whole change, with its tests and docs. The subject is a [Conventional
Commit](https://www.conventionalcommits.org) of at most 72 characters: `type(scope): what is now true`. The type is
`feat`, `fix`, `perf`, `refactor`, `docs`, `test`, `build`, `ci`, `chore` or `revert`. The scope is a crate without its
`urtext-`, or a doc, in lower case; it can be left out. Do not use `!`.

The body gives the cause, the times before and after if speed is the point, what is read differently and why, and what
was left out. The trailers follow:

| Trailer | When |
| :--- | :--- |
| `Release-note` | on a `feat`, `fix` or `perf` that a host would notice: one sentence of at most 140 characters, or `none` before the first release |
| `Issue`, `Regressed-by` | when the commit answers one |
| `Reviewed` | on every commit on `main`, last: the reviews that took place. The maintainer who merges it adds this |

No attribution lines.

A contribution is under [GPL-3.0-or-later](LICENSE).

## Make a release

For a maintainer. A patch version breaks no caller; before 1.0, a minor version may.

1. Set `version` in `Cargo.toml`, run `cargo check --workspace` and `cargo update --workspace --manifest-path
   tools/fuzz/Cargo.toml`, name the new tag in the [README](README.md), and give the version a heading in
   [CHANGELOG](CHANGELOG.md), with how to move if the interface changed.
2. Merge that to `main`, and wait until its checks are green.
3. Tag that commit `v<version>` and push the tag. [The workflow](.github/workflows/release.yml) builds the tool for
   Windows, Linux and macOS, and drafts a release.
4. Try the program for your system, then publish the draft. A tag never moves: fix a mistake with a new version.
