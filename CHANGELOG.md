# Changelog

Changes that matter to a program that links Urtext, newest first.

## 0.2.1

The program can be downloaded for each system. 0.2.0 was tagged, but has no release, as its licences could not be packed.
The library is the same.

## 0.2.0

This version reads Unity games, plays animations of both engines, and changes some names. How to move is at the end.

### Unity

`urtext-unity` is new. It opens Unity's archives, also scrambled ones, and reads serialized files and any object in them
that has a type tree. `Indexer` lists the assets of a whole game by class, name and path, in pages that a host can save.
`Trees::supply` takes the type trees that a game's files lack, as text, and says which of them have the engine's hash.
`Game` opens them, and follows a reference from one file to another. Each thread has a `Worker`, which keeps the last
files.

`Mesh` reads a mesh of Unity 2019 or later, tried on 2019.4: its sections, vertices, bone hashes and blend shapes.
`SkinnedRenderer` ties it to its materials and bones, and `Game::skeleton` reads those bones with every joint above
them. `Texture` reads a texture of one image, whole or without its largest levels, and `Pixels` gives each level,
unpacked if Crunch packed it. `Material` gives the textures, numbers and colours that a surface sets by name, and
refers to its `Shader`, whose name is read but not its programs. `Transform` and `GameObject` read the objects of a
scene. `Game::fetch` reads the vertices or pixels, which often lie in a file of their own.

`AnimationClip` reads an animation of Unity 2018 or later, as the engine builds it or as a legacy clip, also where a game
packs it with ACL. Its tracks say what it moves: joints, blend shapes and other properties, by the hash of the path that
`Skeleton::joints_of` finds. An `animation::Player` writes the pose of the joints at any time, or gives every number.

`AssetBundle` gives what an archive's bundle lists by path.

### Unreal Engine

`urtext-unreal` reads the animations of Unreal 4.26 and 4.27, as `AnimSequence` and `AnimMontage`, and a `Skeleton` on its
own. `Streams::clip` opens the movement of an animation, and an `animation::Player` gives the pose of each bone and the
value of each curve at any time. A montage states which animations it plays and when, and both state their events. It
links the crate `portamento`.

What several hosts had each written for themselves is in `urtext-unreal`:

- `is_archive` says which files to open, and `Archive::patch` orders the archives of several folders.
- `Keys::in_text` reads the keys in a list, or in the JSON that other tools keep them in, and refuses a mistyped one.
- `Material::inherit` takes from an instance's parents what it leaves alone. A material also states its `blend`, and a
  `TextureParameter` whether it is a `default`.
- `names::package_stem` and `names::part_stem` tell which files make up a package.
- `files::safe_path` gives the place to write a file of an archive to, unless it would leave the folder.

The tool `urtext` mounts the patches of every folder after all other archives, as the engine does.

Fixed:

- An encrypted file of a pak whose index is plain was read as noise, and is refused.
- A package in a pak without its `.uexp` is refused with `Missing`, which names that file.
- A skeletal mesh of an engine before Unreal 4.26 is refused by its version.
- A property's value that does not use all its bytes is `Value::Unread`. Some were read as if they were whole.

### Both

`OnDisk::closed` reads one of many thousand files without opening them all: they share a few `Handles`, which stay open
between reads. `read_at::Ahead` reads a source in windows, for a reader that takes many small steps.

### Move from 0.1.0

`Refused` is worded for any engine:

| In 0.1.0 | Now |
| :--- | :--- |
| `NoKey(Guid)` | `NoKey(Some(name))`, the GUID as `Guid::spelled` writes it |
| `NoScripts` | `Missing`, which names the file to open |
| `Unversioned` | `NoLayouts` |
| `Unmapped` | `NoLayoutOf` |
| `Layout` | `Malformed` |
| `Version(0)`, for a package that states no engine version | `Unsure` |
| `Io(NotFound)`, for a container without one of its `.ucas` files | `Missing` |
| `Virtual` | `Unsupported` |

Some names of `urtext-unreal` changed:

| In 0.1.0 | Now |
| :--- | :--- |
| `Opened::header`, a field | a method |
| `SkeletalMesh::skeleton` | `bones`, as `Skeleton` is a type of its own |
| `Moved::by` | `position`, as in `urtext-unity` |
| `Value::Bytes(Vec<u8>)` | `Value::Bytes(&[u8])`, borrowed from the package |
| `assets::{find_value_by, Frozen, Scripts, Shared}` | in `packages`, beside the types of a `Mappings` |
| `assets::Payloads` | in `urtext-packages`, as `Streams` does its work |
| `SkeletalMesh::morphs(&Package, …)` | borrows the package for as long as the morph targets live |

For a program that uses the parts:

- The readers of asset classes moved from `urtext-packages` to `urtext-classes`, Unreal's strings, booleans and `Guid`
  from `urtext-cursor` to `urtext-fields`, and the codecs an archive names from `urtext-blocks` to `urtext-index`.
- `kraken::Decoder::decode` returns nothing where it returned the length, which was always that of its output. It fails
  with `kraken::Refused`, which tells an unknown codec from a damaged block, in place of `Corrupt`.
- An `Entry` borrows its pak, so `Extractor::read` and `read_range` no longer take the `Pak`.
- `bc7prep::Header::payload_len` is private.
- `Codec::Lzma` is new, and links the crate `lzma-rust2`.

## 0.1.0

The first release. The [README](README.md#formats) says what it reads.
