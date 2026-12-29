# Notices

Urtext is [GPL-3.0-or-later](LICENSE), Copyright 2026 stringwright. It derives from the projects below. A program that
ships Urtext must name them and carry the licence texts linked here.

## Kraken

[`crates/base/kraken`](crates/base/kraken) decodes Oodle's Kraken, Mermaid, Selkie and Leviathan. It is derived from
[oozextract](https://crates.io/crates/oozextract) 0.5.7, under the [MIT licence](crates/base/kraken/LICENSE-MIT).
oozextract is a Rust port of [ooz](https://github.com/powzix/ooz), whose `kraken.cpp` is "Copyright (C) 2016, Powzix"
under the GNU General Public License, version 3 or later. This crate is therefore under the GPL.

## BC7Prep

[`crates/base/bc7prep`](crates/base/bc7prep) undoes Oodle Texture's BC7Prep. It is a Rust port of the decoder in
[CUE4Parse](https://github.com/FabianFG/CUE4Parse), under the [Apache License 2.0](crates/base/bc7prep/LICENSE-APACHE),
with one change: mode 7's p-bits in the switched colour space are read whole. CUE4Parse's file says it is an independent
reimplementation that used the source of Epic Games' Oodle SDK as a reference.

## Pak entries

`src/entry.rs` in [`crates/unreal/pak`](crates/unreal/pak) reads two changes some games make to a pak entry: the bits of
its first word in another order, and a file encrypted in part. The order of the bits is taken from CUE4Parse's pak
reader, under the same [Apache License 2.0](crates/unreal/pak/LICENSE-APACHE), rewritten in Rust.

## Formats learnt from other projects

The readers of these formats were written from what these projects show, and contain none of their code:

- **CUE4Parse**: the changes games make to Unreal's packages; `.usmap` files; Unreal 5's properties, textures, meshes
  and materials; animations; and the structs the engine writes in a binary format of their own.
- **CUE4Parse and [retoc](https://github.com/trumank/retoc)** (MIT licence): IoStore tables, the packages and shader
  libraries inside them, and Unreal 5's `.uasset`.
- **[texture2ddecoder](https://crates.io/crates/texture2ddecoder)** (MIT or Apache-2.0 licence): what
  [Unity's form of Crunch](https://github.com/Unity-Technologies/crunch/tree/unity) (zlib licence) writes, which
  [`crates/base/crunch`](crates/base/crunch) decodes. [Crunch](https://github.com/BinomialLLC/crunch) itself is in the
  public domain.
- **[AnimeStudio](https://github.com/Escartem/AnimeStudio)** (MIT licence): the archives marked `mhy1`, whose tables are
  not here, and how a game keeps the clips of ACL in Unity's animations.
- **[rabex](https://crates.io/crates/rabex)** (MIT or Apache-2.0 licence): Unity's archives, serialized files and type
  trees, and the names every engine holds, listed in `src/names.rs` of [`crates/unity/trees`](crates/unity/trees).

## Dependencies

[Portamento](https://github.com/tonewright/portamento), which decodes animations, is of the same authors and licence as
Urtext. It is a port of the [Animation Compression Library](https://github.com/nfrechette/acl), whose MIT licence is in its
own notices.

The other crates Urtext links are under the MIT, Apache 2.0, Zlib or BSD licences, which `cargo deny --locked check licenses`
enforces. Three of them are decoders that a program shipping Urtext must name: `zlib-rs`, under the Zlib licence; Meta's
Zstandard, through `zstd-sys`, under the BSD licence; and `lzma-rust2`, under the Apache 2.0 licence.

The [CUE4Parse half of the benchmark](tools/bench/cue4parse) builds against a checkout of CUE4Parse that you supply.

Oodle, Unreal Engine and Unity are trademarks of their owners, who have no part in Urtext.
