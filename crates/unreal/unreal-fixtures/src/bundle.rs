// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use urtext_ids::{hashed, PackageId};

use crate::W;

const SCRIPT: u64 = 1 << 62;
const PACKAGE: u64 = 2 << 62;
const NOTHING: u64 = u64::MAX;

/// The engine a fixture container's package was cooked by, as far as its header tells them apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Engine {
    /// 4.26 and 4.27.
    Four,
    /// 5.0 and 5.1.
    Five0,
    /// 5.2.
    Five2,
    /// 5.3.
    Five3,
    /// 5.4 and 5.5.
    Five4,
    /// 5.6 to 5.8.
    Five6,
}

impl Engine {
    /// Every one, the oldest first.
    pub const ALL: [Engine; 6] = [Engine::Four, Engine::Five0, Engine::Five2, Engine::Five3, Engine::Five4, Engine::Five6];
}

/// An object a fixture container's package names by its hash.
#[derive(Clone, Copy)]
pub enum Held {
    /// Nothing.
    Nothing,
    /// One of the engine's own, by its path, its parts told apart by a `/` (`/Script/Engine/Texture2D`).
    Script(&'static str),
    /// The object at this path in the package [`Bundle::packages`] counts so.
    Package(usize, &'static str),
    /// Another object the package exports.
    Export(u32),
}

/// An object a fixture container's package exports.
pub struct Shown {
    /// Its name.
    pub name: &'static str,
    /// The export it lies in.
    pub outer: Held,
    /// Its class.
    pub class: Held,
    /// Its path in the package where another may import it.
    pub public: Option<&'static str>,
    /// Its object flags.
    pub flags: u32,
    /// Its serialized bytes.
    pub data: Vec<u8>,
}

/// A payload a fixture container's package places in its header, from 5.2 on: its offset, its length, its flags and the
/// number of the file it lies in.
pub type Payload = (u64, u64, u32, u8);

/// A fixture container's package: what its header says and what it exports.
pub struct Bundle {
    /// What cooked it.
    pub engine: Engine,
    /// The path the engine names it by.
    pub path: &'static str,
    /// The names its objects use beside those of its exports.
    pub names: Vec<&'static str>,
    /// The packages it imports from.
    pub packages: Vec<&'static str>,
    /// What it imports.
    pub imports: Vec<Held>,
    /// What it exports, serialized in the reverse order.
    pub exports: Vec<Shown>,
    /// Its payloads.
    pub payloads: Vec<Payload>,
    /// Whether it lists its payloads before its imports, as every engine up to 5.8 does from 5.2 on.
    pub tabled: bool,
    /// The engine's file version it states, where it does.
    pub stated: Option<i32>,
    /// Its package flags.
    pub flags: u32,
}

impl Default for Bundle {
    fn default() -> Self {
        Bundle { engine: Engine::Five4, path: "/Game/Hats/Top", names: Vec::new(), packages: Vec::new(), imports: Vec::new(), exports: Vec::new(), payloads: Vec::new(), tabled: true, stated: None, flags: 0x8000_0000 }
    }
}

/// `names` and their hashes as Unreal 5 writes them together, one with a character past ASCII in UTF-16.
pub(crate) fn batch(w: &mut W, names: &[&str]) {
    w.u32(names.len() as u32);
    if names.is_empty() {
        return;
    }
    let texts: Vec<Vec<u8>> = names.iter().map(|name| text(name)).collect();
    w.u32(texts.iter().map(Vec::len).sum::<usize>() as u32).u64(0xc164_0000).zeros(8 * names.len());
    names.iter().for_each(|name| w.0.extend(length(name)));
    w.0.extend(texts.concat());
}

fn length(name: &str) -> [u8; 2] {
    match name.is_ascii() {
        true => name.len() as u16,
        false => name.encode_utf16().count() as u16 | 0x8000,
    }.to_be_bytes()
}

fn text(name: &str) -> Vec<u8> {
    match name.is_ascii() {
        true => name.as_bytes().to_vec(),
        false => name.encode_utf16().flat_map(u16::to_le_bytes).collect(),
    }
}

/// The engine's own objects at `paths`, as [`Held::Script`] spells each, and what every container keeps of them: Unreal 5's
/// chunk, then Unreal 4's names and objects. One written `path=class` is a class's default object.
pub fn scripts(paths: &[&str]) -> (Vec<u8>, Vec<u8>, Vec<u8>) {
    let (mut names, mut objects) = (Vec::new(), W::default());
    objects.i32(paths.len() as i32);
    for path in paths {
        let (path, class) = path.split_once('=').map_or((*path, None), |(path, class)| (path, Some(class)));
        let (outer, name) = path.rsplit_once('/').filter(|(outer, _)| outer.matches('/').count() > 1).map_or((None, path), |(outer, name)| (Some(outer), name));
        let (stem, number) = name.rsplit_once('_').and_then(|(stem, n)| Some((stem, n.parse::<u32>().ok()? + 1))).unwrap_or((name, 0));
        objects.u32(names.len() as u32 | 2 << 30).u32(number).u64(script(path)).u64(outer.map_or(NOTHING, script)).u64(class.map_or(NOTHING, script));
        names.push(stem);
    }
    let mut five = W::default();
    batch(&mut five, &names);
    five.0.extend(&objects.0);
    (five.0, run(&names), objects.0)
}

fn run(names: &[&str]) -> Vec<u8> {
    let mut out = Vec::new();
    for name in names {
        out.extend(length(name));
        if !name.is_ascii() && out.len() % 2 == 1 {
            out.push(0);
        }
        out.extend(text(name));
    }
    out
}

fn script(path: &str) -> u64 {
    hashed(path) & !(3 << 62) | SCRIPT
}

fn whole(package: &str, object: &str) -> u64 {
    hashed(&format!("{package}/{object}")) & !(3 << 62) | PACKAGE
}

impl Bundle {
    /// The package's bytes, its header and its objects after it.
    pub fn bytes(&self) -> Vec<u8> {
        if self.engine == Engine::Four { self.four() } else { self.five() }
    }

    pub(crate) fn named(&self) -> Vec<&'static str> {
        let mut names = vec![self.path];
        names.extend(&self.names);
        self.exports.iter().map(|export| export.name).for_each(|name| if !names.contains(&name) { names.push(name) });
        names
    }

    fn object(&self, held: Held, hashes: &mut Vec<u64>) -> u64 {
        match held {
            Held::Nothing => NOTHING,
            Held::Script(path) => script(path),
            Held::Export(n) => n.into(),
            Held::Package(package, object) if self.engine == Engine::Four => whole(self.packages[package], object),
            Held::Package(package, object) => {
                hashes.push(hashed(object));
                PACKAGE | (package as u64) << 32 | (hashes.len() as u64 - 1)
            }
        }
    }

    // Its imports, its exports and the hashes both name others by, an export's place counted from `header`.
    fn maps(&self, header: u64) -> (W, W, Vec<u64>) {
        let (mut imports, mut exports, mut hashes, names) = (W::default(), W::default(), Vec::new(), self.named());
        self.imports.iter().for_each(|&held| _ = imports.u64(self.object(held, &mut hashes)));
        for (n, export) in self.exports.iter().enumerate() {
            let after: usize = self.exports[n + 1..].iter().map(|export| export.data.len()).sum();
            exports.u64(header + after as u64).u64(export.data.len() as u64);
            exports.u32(names.iter().position(|name| *name == export.name).expect("named") as u32).u32(0);
            exports.u64(self.object(export.outer, &mut hashes)).u64(self.object(export.class, &mut hashes)).u64(NOTHING).u64(NOTHING);
            exports.u64(match (export.public, self.engine) {
                (Some(path), Engine::Four) => whole(self.path, path),
                (Some(path), _) => hashed(path),
                (None, Engine::Four) => NOTHING,
                (None, _) => 0,
            });
            exports.u32(export.flags).zeros(4);
        }
        (imports, exports, hashes)
    }

    fn entries(&self) -> W {
        let mut entries = W::default();
        for command in 0..2 {
            (0..self.exports.len() as u32).rev().for_each(|n| _ = entries.u32(n).u32(command));
        }
        entries
    }

    fn objects(&self) -> Vec<u8> {
        self.exports.iter().rev().flat_map(|export| export.data.clone()).collect()
    }

    fn four(&self) -> Vec<u8> {
        let names = run(&self.named());
        let mut graph = W::default();
        graph.i32(self.packages.len() as i32);
        self.packages.iter().for_each(|path| _ = graph.u64(PackageId::of(path).0).i32(1).i32(0).i32(0));
        let (imports, exports, _) = self.maps(0);
        let mut bundles = W::default();
        bundles.u32(0).u32(2 * self.exports.len() as u32).0.extend(self.entries().0);
        let mut w = W::default();
        w.u32(0).u32(0).u32(0).u32(0).u32(self.flags).u32(1_000).u32(64).u32(names.len() as u32);
        let hashes = (64 + names.len()).next_multiple_of(8);
        w.u32(hashes as u32).u32(8);
        let mut at = hashes + 8;
        for map in [&imports, &exports, &bundles, &graph] {
            w.u32(at as u32);
            at += map.0.len();
        }
        w.u32(graph.0.len() as u32).u32(0);
        w.0.extend(names);
        w.0.resize(hashes + 8, 0);
        w.0.extend([imports.0, exports.0, bundles.0, graph.0, self.objects()].concat());
        w.0
    }

    fn five(&self) -> Vec<u8> {
        let single = self.engine >= Engine::Five3;
        let mut head = W::default();
        if let Some(version) = self.stated {
            head.u32(3).i32(522).i32(version).i32(0).i32(1).zeros(20);
        }
        let celled = head.at() as usize;
        if self.engine == Engine::Five6 {
            head.zeros(8);
        }
        batch(&mut head, &self.named());
        let summary = if single { 52 } else { 44 };
        if self.engine >= Engine::Five2 && self.tabled {
            if self.engine >= Engine::Five4 {
                let pad = (8 - (summary + head.at() + 8) % 8) % 8;
                head.u64(pad).zeros(pad as usize);
            }
            head.u64(32 * self.payloads.len() as u64);
            for &(offset, len, flags, file) in &self.payloads {
                head.u64(offset).u64(u64::MAX).u64(len).u32(flags).u8(file).zeros(3);
            }
        }
        let aligned = (summary + head.at()).next_multiple_of(8) - summary;
        head.0.resize(aligned as usize, 0);
        let (imports, exports, hashes) = self.maps(0);
        let hashes: Vec<u8> = hashes.iter().flat_map(|hash| hash.to_le_bytes()).collect();
        let entries = self.entries();
        let mut tail = vec![hashes, imports.0, exports.0, entries.0];
        if single {
            let mut paths = W::default();
            batch(&mut paths, &self.packages);
            self.packages.iter().for_each(|_| _ = paths.u32(0));
            tail.extend([vec![0; 20 * self.exports.len()], Vec::new(), paths.0]);
        } else {
            tail.push(vec![0; 16]);
        }
        let mut places = Vec::new();
        let mut at = summary as usize + head.0.len();
        for part in &tail {
            places.push(at as u32);
            at += part.len();
        }
        if self.engine == Engine::Five6 {
            (0..2).for_each(|n| head.0[celled + 4 * n..][..4].copy_from_slice(&places[3].to_le_bytes()));
        }
        let mut w = W::default();
        w.u32(self.stated.is_some().into()).u32(at as u32).u32(0).u32(0).u32(self.flags).u32(1_000);
        places.iter().for_each(|&place| _ = w.u32(place));
        assert_eq!(w.at(), summary, "a header of its length");
        w.0.extend([head.0, tail.concat(), self.objects()].concat());
        w.0
    }
}
