# Changelog

Changes that matter to a program that links Urtext, newest first.

## Not yet released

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
