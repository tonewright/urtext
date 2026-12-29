# Using the library

**Status:** built, 2026-12-29. Which call to start with for each task, in Unreal and in Unity, and an example for Unity.

The full API is in `cargo doc --open --no-deps -p urtext-unreal -p urtext-unity`, run in a checkout. Any number of threads
can read one `Game`, each with its own `Worker`. Pixels come as the game stores them, and
[Tessitura](https://github.com/tonewright/tessitura) decodes them.

## Unreal Engine

The [README](../README.md#library) has an example, and three [others](../crates/unreal/unreal/examples) run on a game:
`texture` writes a DDS file, `mesh` an OBJ file, and `properties` reads objects on every core. Set `URTEXT_KEYS` to the
game's keys, separated by spaces, and `URTEXT_USMAP` to the path of its `.usmap` file.

| Task | Start with |
| :--- | :--- |
| List the files, or read one as it is | `Game::files`, then `Mounted::paths` or `Mounted::read` |
| Read a texture, or a mesh | `Texture::read`, `Streams::pixels`; `SkeletalMesh::read` or `StaticMesh::read`, `Streams::buffers` |
| Play an animation, or see what a montage plays | `AnimSequence::read`, `Streams::clip`, `animation::Player`; `AnimMontage::read` |
| Read a material, a data table, or any object's properties | `Material::read`, `DataTable::read`, `Object::properties` |
| Read a package without property names | `Mappings::read`, `Game::with_mappings` |
| Read a game with a modified engine, or packages that state no version | `PakDepartures`, `Departures` |

## Unity

Print the size of every texture:

```rust,no_run
use std::path::Path;
use urtext_unity::{Indexer, OnDisk, Refused, Texture, Wanted, Worker};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // List the textures that each file holds. A page can be saved, and lasts until its file changes.
    let (mut files, mut worker) = (Vec::new(), Worker::default());
    let indexer = Indexer::new(Wanted::new(Texture::CLASSES.iter().copied()));
    for file in Path::new("Game_Data/StreamingAssets").read_dir()? {
        let (path, name) = file.map(|file| (file.path(), file.file_name().to_string_lossy().into_owned()))?;
        if path.is_dir() {
            continue;
        }
        let disk = OnDisk::open(&path)?;
        match indexer.page(&name, &disk, &mut worker) {
            Ok(page) => files.push((disk, page)),
            Err(Refused::Magic) => println!("{name} is of another kind"),
            Err(why) => return Err(why.into()),
        }
    }
    let game = indexer.game(files)?;
    for asset in game.catalogue().assets() {
        let file = game.open(asset.file, &mut worker)?;
        let loaded = game.load(&file, asset.id, &mut worker)?;
        match Texture::read(&loaded.fields()?) {
            Ok(Some(texture)) => println!("{}: {:?} {}x{}", texture.name, texture.format, texture.width, texture.height),
            Ok(None) => {}
            Err(why) => println!("{}: {why}", asset.name),
        }
    }
    Ok(())
}
```

| Task | Start with |
| :--- | :--- |
| Read a texture's pixels, or a mesh's vertices | `Game::fetch`, then `Texture::pixels` or `Mesh::vertices` |
| Follow a reference, or find the bones of a mesh | `Game::follow`; `SkinnedRenderer::read`, `Game::skeleton`, `Skeleton::joints_of` |
| Play an animation | `AnimationClip::read`, `AnimationClip::clip`, `animation::Player` |
| Read any object | `Loaded::fields` |
| Read a game whose files lack type trees | `Indexer::is_current` if other files of it have them, or `Trees::supply` |
| Read archives that the game scrambled | `Indexer::with_tables`, with the tables you supply |

Two [examples](../crates/unity/unity/examples) run on a game: `objects` lists or shows the objects of a file, and `models`
lists the meshes that bones move. Set `URTEXT_TABLES` to the file of the game's scramble tables, and `URTEXT_LAYOUTS` to
one of the type trees that its files lack.

## Speed

If your tool is built for size, or runs in debug, set `opt-level = 3` under `[profile.release.package."*"]` or
`[profile.dev.package."*"]`. Cargo takes this from your workspace alone.
