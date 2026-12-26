# Changelog

**Status:** record, 2026-12-26. What changed for a program that links Urtext, the newest first.

## Not yet released

The first release will be 0.1.0. What it reads is in the [README](README.md#what-it-reads).

- A package is a `Header`, read first, then a `Package`, whose `Object`s every reader takes: `package.find(Texture::read)`.
  Before, each took a package and its bytes apart, and read the first object of its kind alone.
- A package is found by the name the game gives it, as a material names its textures.
- Vectors, rotations, colours, GUIDs and times are read; they were named and left out.
- Each asset of a package is read, and a texture's level gives its own pixels: `loaded.streams.pixels(&texture.levels[0])`.
- A package whose objects lie over each other is refused.
- A mesh's buffers give a vertex's position, normal, tangent, texture coordinates and colour as numbers, beside the bytes.
- What is not supported is told apart from what is damaged, and names the struct or class.
- A container's packages are refused where the game's global container is not mounted; their objects had no class.
- Unreal 5's version 12 paks list their files under their whole names.
