# Notices

**Status:** built, 2026-12-24. The work of others that Urtext derives from or was checked against, and what a program that ships it must carry.

Urtext itself is [GPL-3.0-or-later](LICENSE), Copyright 2026 stringwright. A program that ships it names the projects
below and carries the licence texts linked here.

## Kraken

[`crates/base/kraken`](crates/base/kraken) decodes Oodle's Kraken, Mermaid, Selkie and Leviathan. It is derived from
those paths of [oozextract](https://crates.io/crates/oozextract) 0.5.7, offered under the [MIT licence](crates/base/kraken/LICENSE-MIT).
oozextract is a Rust port of [ooz](https://github.com/powzix/ooz), whose `kraken.cpp` is "Copyright (C) 2016, Powzix"
under the GNU General Public License, version 3 or any later. This crate is therefore under the GPL, as Urtext is.

## BC7Prep

[`crates/base/bc7prep`](crates/base/bc7prep) undoes Oodle Texture's BC7Prep. It is a port of the decoder of
[CUE4Parse](https://github.com/FabianFG/CUE4Parse), under the [Apache License
2.0](crates/base/bc7prep/LICENSE-APACHE), rewritten in Rust and changed: mode 7's p-bits in the switched colour space
are read whole. CUE4Parse's file says it is an independent reimplementation, with the source of Epic Games' Oodle SDK
for its reference.

## Pak entries

[`crates/unreal/pak`](crates/unreal/pak)'s `src/entry.rs` reads two departures from the stock entry, its first word's bits
in another order and a file encrypted in part, as CUE4Parse's pak reader does. The order of the bits is taken from it,
under the same [Apache License 2.0](crates/unreal/pak/LICENSE-APACHE), rewritten in Rust.

## Learnt from

Where an engine's packages depart from the stock ones, which [`urtext-packages`](crates/unreal/packages) reads by its
caller's word, was worked out beside CUE4Parse's readers and checked against a game's files. How an IoStore table, a
header of its packages, a package in it, a shader library in one and Unreal 5's `.uasset` are laid
out was learnt from CUE4Parse and from
[retoc](https://github.com/trumank/retoc), under the MIT licence; how a `.usmap` file, Unreal 5's properties, textures, meshes and
materials and the structs an engine writes its own way are, from CUE4Parse. No code of either is in their readers.

## Built with

The crates Urtext links are under the MIT, Apache 2.0, Zlib or BSD licences. Two decode for it: `zlib-rs`, under the Zlib
licence, and Meta's Zstandard, through `zstd-sys`, under the BSD licence, which a program that ships it names. `cargo deny --locked check licenses` holds the
list. The benchmark's [other half](tools/bench/cue4parse) builds against a CUE4Parse its reader fetches; none is here.

Oodle, Unreal Engine and Unity are their owners' trademarks. Urtext is not theirs, and none of them had a part in it.
