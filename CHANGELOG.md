# Changelog

Changes that matter to a program that links Urtext, newest first.

## Not yet released

`urtext-unity` is new. It opens Unity's archives, also scrambled ones, and reads serialized files and any object in them
that has a type tree.

`Codec::Lzma` is new, and links the crate `lzma-rust2`.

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

For a program that uses the parts: Unreal's strings, booleans and `Guid` moved from `urtext-cursor` to `urtext-fields`,
and the codecs an archive names from `urtext-blocks` to `urtext-index`.

## 0.1.0

The first release. The [README](README.md#what-it-reads) says what it reads.
