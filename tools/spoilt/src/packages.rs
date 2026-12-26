// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::borrow::Cow;
use std::sync::LazyLock;

use urtext_iostore::Header;
use urtext_packages::{dxgi, find, inline_maps, parameter_of, properties, rows, Departures, Frozen, Lod, Mappings, MaterialInstance, Package, PackageId, Payloads, Scripts, Ranges, Refused, Shared, SkeletalMesh, StaticMesh, Texture, Unprep};
use urtext_shaders::{texture_binds, ChunkId, ShaderCode, ShaderLibrary};
use urtext_unreal_fixtures::{five_mappings, LONGER_SECTIONS, STILL_DEPARTS};

use crate::parted;

pub(crate) static DEPARTING: Departures = Departures {
    unstated: Some(522),
    levels_flagged: true,
    offsets_from_here: true,
    longer_sections: Some(Cow::Borrowed(LONGER_SECTIONS)),
    longer_skeletons: true,
    bodies_apart: Some(Cow::Borrowed(STILL_DEPARTS[0])),
    level_distances: Some(Cow::Borrowed(STILL_DEPARTS[1])),
    listed_sections: true,
    sparse_distances: true,
    frozen: Some(Frozen { textures: 0xb0, entry: 32 }),
};

static MAPPINGS: LazyLock<Mappings> = LazyLock::new(mapped);

pub(crate) fn mapped() -> Mappings {
    Mappings::read(&five_mappings().bytes()).expect("the fixtures' own")
}

/// The readers of a package and of every object in it: [`crate::joined`]'s flags, whose first bit says whether the
/// engine departs, its `.uasset` and its `.uexp`, which stands for its `.ubulk` too.
pub fn package(input: &[u8]) -> bool {
    let Some((flags, uasset, uexp)) = parted(input) else { return false };
    let departures = if flags & 1 == 0 { &DEPARTING } else { &Departures::STOCK };
    let Ok(package) = Package::read(uasset, departures) else { return false };
    _ = package.path();
    objects(&package.mapped(&MAPPINGS), uexp);
    true
}

/// The reader of a container's package and of every object in it: [`crate::joined`]'s flags as [`package`] takes them, the
/// package, and what its container keeps apart, read as the engine's own objects, those after a game's mappings, and as its
/// list of packages.
pub fn bundle(input: &[u8]) -> bool {
    let Some((flags, bytes, apart)) = parted(input) else { return false };
    let departures = if flags & 1 == 0 { &DEPARTING } else { &Departures::STOCK };
    let (held, apart) = match parted(apart) {
        Some((5, usmap, apart)) => (Mappings::read(usmap).ok(), apart),
        _ => (None, apart),
    };
    let scripts = match parted(apart) {
        Some((4, names, load)) => Scripts::read_apart(names, load),
        _ => Scripts::read(apart),
    }.unwrap_or_default();
    let ids: Vec<PackageId> = Header::read(apart).map(|header| header.packages().take(64).filter_map(|id| header.imported(id).ok()?).flatten().collect()).unwrap_or_default();
    let shared = Shared { scripts: Some(&scripts), imported: (flags & 2 != 0).then(|| ids.to_vec()) };
    let Ok(mut package) = Package::in_container(bytes, shared.clone(), departures) else { return false };
    let Ok(other) = Package::in_container(bytes, shared, departures) else { panic!("read once and not twice") };
    _ = package.path();
    for id in package.unlinked() {
        package.link(id, &other);
    }
    assert!(package.unlinked().is_empty(), "each is linked once");
    _ = Package::header_len(bytes);
    if let Some(held) = &held {
        package = package.mapped(held);
    }
    objects(&package, bytes);
    true
}

pub(crate) fn objects(package: &Package, uexp: &[u8]) {
    _ = (package.name_count(), package.name_texts().count(), package.packages().count(), package.imported_of("Texture2D"));
    let payloads = Payloads { uexp, ubulk: Some(uexp), uptnl: None };
    texture(package, uexp, &payloads);
    mesh(package, uexp, &payloads);
    _ = MaterialInstance::in_package(package);
    _ = MaterialInstance::read(package, uexp);
    for (n, export) in package.exports().iter().enumerate() {
        _ = (package.class(export), package.outer(export), package.reference(n as i32 + 1), package.reference(-(n as i32) - 1));
        if let Ok(stated) = properties(package, export, uexp) {
            _ = find(&stated, &["Hat", "Hat"], |property, step| property.name == *step);
        }
        _ = rows(package, export, uexp);
        if let Ok(data) = package.data(export, uexp) {
            _ = inline_maps(package, data);
        }
    }
}

fn texture(package: &Package, uexp: &[u8], payloads: &Payloads) {
    let Ok(Some(texture)) = Texture::read(package, uexp) else { return };
    _ = dxgi(&texture.format);
    let mut unprep = Unprep::default();
    (0..texture.levels.len()).for_each(|n| _ = texture.level(n, payloads, &mut unprep));
}

fn mesh(package: &Package, uexp: &[u8], payloads: &Payloads) {
    if let Ok(Some(mesh)) = SkeletalMesh::read(package, uexp) {
        _ = mesh.morphs(package, uexp, None);
        for lod in &mesh.lods {
            if let Ok(Some(buffers)) = lod.buffers(payloads) {
                let Ok((_, targets)) = mesh.morphs(package, uexp, Some(&buffers)) else { continue };
                for moved in targets.iter().filter_map(|target| target.moved.as_ref()) {
                    assert!(moved.iter().all(|moved| moved.vertex < buffers.vertices()), "each vertex moved is the level's");
                }
            }
        }
        levels(&mesh.lods, payloads);
    }
    if let Ok(Some(mesh)) = StaticMesh::read(package, uexp) {
        levels(&mesh.lods, payloads);
    }
}

fn levels(lods: &[Lod], payloads: &Payloads) {
    for lod in lods {
        let Ok(Some(buffers)) = lod.buffers(payloads) else { continue };
        let vertices = buffers.vertices() as usize;
        assert_eq!(buffers.tangents().len(), vertices * 2 * usize::from(buffers.tangent()), "each vertex faces somewhere");
        assert_eq!(buffers.coordinates().len(), vertices * buffers.channels() as usize * usize::from(buffers.coordinate()), "each vertex lies on every channel");
        assert!(buffers.colours().is_empty() || buffers.colours().len() == vertices * 4, "each vertex is coloured, or none");
        _ = (buffers.index(), buffers.indices(), buffers.positions());
        lod.sections.iter().for_each(|section| [section.base_vertex, buffers.vertices().saturating_sub(1), u32::MAX].iter().for_each(|&vertex| _ = buffers.influences(section, vertex).count()));
    }
}

/// The reader of a game's mappings: each class's properties by their numbers, and their types.
pub fn mappings(input: &[u8]) -> bool {
    let Ok(read) = Mappings::read(input) else { return false };
    for name in ["Lamp", "Hat", "Clothing"] {
        let Some(schema) = read.schema(name) else { continue };
        for field in (0..600).filter_map(|slot| schema.field(slot)) {
            _ = (format!("{:?}", field.kind), field.kind.schema().is_some());
        }
    }
    _ = (read.enumerated("EBlend", 1), read.version());
    true
}

// A container's shader library, each of its groups the one chunk.
struct Grouped<'a>(&'a [u8], &'a [u8]);

impl Ranges for Grouped<'_> {
    fn len(&self) -> u64 {
        self.0.len() as u64
    }

    fn range(&mut self, from: u64, len: usize, out: &mut Vec<u8>) -> Result<(), Refused> {
        self.0.range(from, len, out)
    }
}

impl ShaderCode for Grouped<'_> {
    fn group(&mut self, _: &ChunkId, out: &mut Vec<u8>) -> Result<(), Refused> {
        *out = self.1.to_vec();
        Ok(())
    }
}

/// The reader of a shader library: its maps looked for in its own bytes, and every map's shaders fetched. One of a
/// container is [`crate::joined`]'s flags 6, its list, and the group its shaders lie in.
pub fn library(input: &[u8]) -> bool {
    match parted(input) {
        Some((6, list, group)) => listed(&mut Grouped(list, group), input),
        _ => listed(&mut &input[..], input),
    }
}

fn listed(code: &mut impl ShaderCode, input: &[u8]) -> bool {
    let Ok(library) = ShaderLibrary::read(code) else { return false };
    _ = library.maps_in(input);
    for map in 0..library.maps().min(16) {
        let shaders = library.shaders(map);
        shaders.iter().for_each(|&shader| _ = library.stage(shader));
        _ = library.fetch(code, shaders, &mut |_, _| ());
    }
    _ = library.fetch(code, &[0, 1], &mut |_, _| ());
    true
}

/// What a shader binds: [`crate::joined`]'s two files, the tables before a shader's code and those after it.
pub fn shader(input: &[u8]) -> bool {
    let Some((_, head, tail)) = parted(input) else { return false };
    let Ok(binds) = texture_binds(head, tail) else { return false };
    binds.iter().for_each(|bind| _ = parameter_of(bind.resource));
    true
}
