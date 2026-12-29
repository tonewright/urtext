// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::borrow::Cow;
use std::sync::LazyLock;

use urtext_iostore::Header as Listing;
use urtext_packages::Payloads;
use urtext_unreal::animation::{At, Player};
use urtext_unreal::assets::{texture_parameter_of, Buffers, InlineMap, Lod, Pose, Unprep};
use urtext_unreal::files::{ChunkId, PackageId, Ranges};
use urtext_unreal::packages::{Frozen, Scripts, Shared};
use urtext_unreal::shaders::{texture_binds, ShaderCode, ShaderLibrary};
use urtext_unreal::{find_value, AnimMontage, AnimSequence, DataTable, Departures, Header, Mappings, Material, Package, Refused, SkeletalMesh, Skeleton, StaticMesh, Texture};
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

/// Runs the reader of a pak's package and of its objects. The input is [`crate::joined`]: flags, the `.uasset`, and the
/// `.uexp`, which is the `.ubulk` too. If the first flag is not set, the engine departs from Unreal's.
pub fn package(input: &[u8]) -> bool {
    let Some((flags, uasset, uexp)) = parted(input) else { return false };
    let departures = if flags & 1 == 0 { &DEPARTING } else { &Departures::STOCK };
    let Ok(package) = Header::read(uasset, departures) else { return false };
    _ = package.path();
    objects(&Package::new(package.with_mappings(&MAPPINGS), uexp));
    true
}

/// Runs the reader of a container's package and of its objects. The input is [`crate::joined`]: flags, the package, and
/// what its container keeps apart. The second flag says that the ids it imports from are known.
///
/// What is apart is read as the engine's own objects and as the container's header. It may be a joined input itself:
/// with flags 5 a game's mappings come first, and with flags 4 it is Unreal 4's names and objects.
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
    let ids: Vec<PackageId> = Listing::read(apart).map(|header| header.packages().take(64).filter_map(|id| header.imported(id).ok()?).flatten().collect()).unwrap_or_default();
    let shared = Shared { scripts: Some(&scripts), imported: (flags & 2 != 0).then(|| ids.to_vec()) };
    let Ok(mut package) = Header::in_container(bytes, shared.clone(), departures) else { return false };
    let Ok(other) = Header::in_container(bytes, shared, departures) else { panic!("read once and not twice") };
    _ = package.path();
    for id in package.unlinked() {
        package.link(id, &other);
    }
    assert!(package.unlinked().is_empty(), "each is linked once");
    _ = Header::header_len(bytes);
    if let Some(held) = &held {
        package = package.with_mappings(held);
    }
    objects(&Package::new(package, bytes));
    true
}

pub(crate) fn objects(package: &Package) {
    let header = package.header();
    _ = (header.name_count(), header.name_texts().count(), header.packages().count(), header.imported_of("Texture2D"), header.exported(Material::CLASSES).is_some());
    let payloads = Payloads { uexp: package.bytes(), ubulk: Some(package.bytes()), uptnl: None };
    for object in package.objects() {
        _ = (object.name(), object.class(), object.outer().map(|outer| outer.number()), format!("{object:?}"));
        _ = (header.reference(object.number() as i32 + 1), header.reference(-(object.number() as i32) - 1));
        if let Ok(stated) = object.properties() {
            _ = find_value(&stated, &["Hat", "Hat"]);
        }
        _ = (DataTable::read(object).map(|table| table.map(|table| table.rows.len())), InlineMap::read(object).map(|maps| maps.map(|maps| maps.len())), object.inner().count(), Material::read(object).map(|read| read.is_some()));
        if let Ok(Some(read)) = Texture::read(object) {
            texture(&read, &payloads);
        }
        if let Ok(Some(mesh)) = SkeletalMesh::read(object) {
            skeletal(&mesh, package, &payloads);
        }
        if let Ok(Some(mesh)) = StaticMesh::read(object) {
            mesh.lods.iter().for_each(|lod| _ = buffers(lod, &payloads));
        }
        _ = (Skeleton::read(object).map(|read| read.is_some()), AnimMontage::read(object).map(|read| read.is_some()));
        if let Ok(Some(sequence)) = AnimSequence::read(object) {
            played(&sequence, &payloads);
        }
    }
}

fn texture(texture: &Texture, payloads: &Payloads) {
    _ = texture.dxgi();
    let mut unprep = Unprep::default();
    for level in &texture.levels {
        if let Ok(Some(bytes)) = payloads.at(level.place) {
            _ = level.pixels(bytes, &mut unprep);
        }
    }
}

fn played(sequence: &AnimSequence, payloads: &Payloads) {
    let Ok(Some(bytes)) = payloads.at(sequence.place) else { return };
    let Ok(clip) = sequence.clip(bytes) else { return };
    let (mut player, mut pose) = (Player::default(), [Pose { rotation: [0.0; 4], translation: [0.0; 3], scale: [0.0; 3] }; 4]);
    for at in [At::Sample(0), At::Seconds(clip.duration() / 2.0), At::Sample(clip.samples()), At::Seconds(f32::NAN), At::Seconds(f32::INFINITY)] {
        player.pose(&clip, at, &mut pose);
        assert_eq!(player.curves(&clip, at).len(), sequence.curves.len(), "each curve has a value");
    }
}

fn skeletal(mesh: &SkeletalMesh, package: &Package, payloads: &Payloads) {
    _ = mesh.morphs(package, None);
    for buffers in mesh.lods.iter().filter_map(|lod| buffers(lod, payloads)) {
        let Ok(morphs) = mesh.morphs(package, Some(&buffers)) else { continue };
        for moved in morphs.targets.iter().filter_map(|target| target.moved.as_ref()) {
            assert!(moved.iter().all(|moved| moved.vertex < buffers.vertex_count()), "each vertex moved is the level's");
        }
    }
}

fn buffers<'p>(lod: &Lod, payloads: &Payloads<'p>) -> Option<Buffers<'p>> {
    let buffers = lod.buffers(payloads.at(lod.place).ok()??).ok()?;
    let vertices = buffers.vertex_count() as usize;
    assert_eq!(buffers.tangents().len(), vertices * 2 * usize::from(buffers.tangent_size()), "each vertex faces somewhere");
    assert_eq!(buffers.uvs().len(), vertices * buffers.uv_channels() as usize * usize::from(buffers.uv_size()), "each vertex lies on every channel");
    assert!(buffers.colours().is_empty() || buffers.colours().len() == vertices * 4, "each vertex is coloured, or none");
    let last = buffers.vertex_count().checked_sub(1);
    let whole = |n| buffers.position(n).is_some() && buffers.tangent(n).is_some() && buffers.normal(n).is_some() && (0..buffers.uv_channels()).all(|channel| buffers.uv(n, channel).is_some());
    assert!(last.is_none_or(whole) && !whole(buffers.vertex_count()) && !whole(u32::MAX), "each vertex reads, and none past them");
    for section in &lod.sections {
        assert_eq!(buffers.section_indices(section).len(), section.count as usize, "each section's indices are there");
        [section.base_vertex, last.unwrap_or(0), u32::MAX].iter().for_each(|&vertex| _ = buffers.influences(section, vertex).count());
    }
    Some(buffers)
}

/// Runs the reader of a mappings file, and looks up the properties of three classes.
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

/// Runs the reader of a shader library. The input is a library file, or [`crate::joined`] with flags 6: a container's
/// list and the one chunk that stands for each of its groups.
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

/// Runs the reader of a shader's texture bindings. The input is [`crate::joined`]: unused flags, the tables before the
/// shader's code, and the data after it.
pub fn shader(input: &[u8]) -> bool {
    let Some((_, head, tail)) = parted(input) else { return false };
    let Ok(binds) = texture_binds(head, tail) else { return false };
    binds.iter().for_each(|bind| _ = texture_parameter_of(bind.resource));
    true
}
