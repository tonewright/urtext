// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::{Bundle, Held, W};

const UNVERSIONED: u32 = 0x2000;

/// How Unreal 5 writes a fixture's package in the files a pak keeps.
#[derive(Clone, Copy, Debug)]
pub struct Filed {
    /// The engine's file version its files are laid out by.
    pub version: i32,
    /// Whether an import names the package it is of, as from 5.8 on, which shares 5.7's version.
    pub placed: bool,
    /// Whether it holds an import of Verse's after its exports, as one from 5.6 on may.
    pub celled: bool,
}

impl Filed {
    /// The plain files of `version`.
    pub fn of(version: i32) -> Filed {
        Filed { version, placed: false, celled: false }
    }
}

// What a package imports, one in another: an object's class, the import it lies in and its name.
#[derive(Default)]
struct Imports(Vec<(&'static str, i32, String)>);

impl Imports {
    // The import of `package`, listed where it is not yet.
    fn package(&mut self, package: &str) -> i32 {
        let at = self.0.iter().position(|held| held.1 == 0 && held.2 == package).unwrap_or_else(|| {
            self.0.push(("Package", 0, package.to_string()));
            self.0.len() - 1
        });
        -(at as i32) - 1
    }

    fn object(&mut self, class: &'static str, package: &str, name: &str) -> i32 {
        let outer = self.package(package);
        self.0.iter().position(|held| held.1 == outer && held.2 == name).map_or_else(|| {
            self.0.push((class, outer, name.to_string()));
            -(self.0.len() as i32)
        }, |at| -(at as i32) - 1)
    }
}

impl Bundle {
    /// The same package as a pak keeps it: its `.uasset` and its `.uexp`, its objects in order, stating its version where
    /// this states one. What it imports comes first, in its order, each an object of a package.
    pub fn filed(&self, filed: &Filed) -> (Vec<u8>, Vec<u8>) {
        let (version, stated) = (filed.version, self.stated.is_some());
        let mut imports = Imports(self.imports.iter().map(|_| ("None", 0, String::new())).collect());
        let named = |imports: &mut Imports, held: Held| match held {
            Held::Nothing => 0,
            Held::Export(n) => n as i32 + 1,
            Held::Script(path) => {
                let (package, name) = path.rsplit_once('/').expect("an object of a package");
                imports.object("Class", package, name)
            }
            Held::Package(n, name) => imports.object("Object", self.packages[n], name),
        };
        for (n, &held) in self.imports.iter().enumerate() {
            let at = named(&mut imports, held);
            imports.0[n] = imports.0[(-at) as usize - 1].clone();
        }
        let exports: Vec<_> = self.exports.iter().map(|export| (named(&mut imports, export.class), named(&mut imports, export.outer), export)).collect();
        let mut names: Vec<String> = self.named().iter().map(|name| name.to_string()).collect();
        for name in imports.0.iter().flat_map(|held| [held.0, &held.2]) {
            if !names.iter().any(|known| known == name) {
                names.push(name.to_string());
            }
        }
        let named = |w: &mut W, name: &str| _ = w.u32(names.iter().position(|known| known == name).expect("named") as u32).u32(0);

        let mut maps = [W::default(), W::default(), W::default(), W::default()];
        for name in &names {
            maps[0].fstring(name).zeros(4);
        }
        for (class, outer, name) in &imports.0 {
            maps[1].zeros(8);
            named(&mut maps[1], class);
            maps[1].i32(*outer);
            named(&mut maps[1], name);
            maps[1].zeros(if filed.placed { 8 } else { 0 } + 4);
        }
        let own = |header: u64| {
            let (mut w, mut at) = (W::default(), header);
            for (class, outer, export) in &exports {
                w.i32(*class).zeros(8).i32(*outer);
                named(&mut w, export.name);
                w.u32(export.flags).u64(export.data.len() as u64).u64(at);
                w.zeros(12 + if version < 1005 { 16 } else { 0 } + if version >= 1006 { 4 } else { 0 } + 4 + 8 + 4 + 20);
                w.zeros(if version >= 1010 && self.flags & UNVERSIONED == 0 { 16 } else { 0 });
                at += export.data.len() as u64;
            }
            w
        };
        maps[2] = own(0);
        let tabled = version >= 1009 && !self.payloads.is_empty();
        if tabled {
            maps[3].u32(if version >= 1013 { 2 } else { 1 }).i32(self.payloads.len() as i32);
            for &(offset, len, flags, file) in &self.payloads {
                maps[3].u32(0);
                if version >= 1013 {
                    maps[3].u8(file);
                }
                maps[3].u64(offset).u64(u64::MAX).u64(len).u64(len).u32(1).u32(flags);
            }
        }
        // What lies after the exports: a cell where asked, then what no reader needs.
        let cell = if filed.celled { 8 } else { 0 };
        let depends = cell + 4 * self.exports.len();
        let lens = [maps[0].at(), maps[1].at(), maps[2].at() + depends as u64, maps[3].at()];
        let head = |places: [u64; 5]| {
            let mut w = W::default();
            let of = |version: i32| if stated { version } else { 0 };
            w.u32(0x9e2a_83c1).i32(if version >= 1016 { -9 } else { -8 }).i32(of(864)).i32(of(522)).i32(of(version)).i32(0);
            if version >= 1016 {
                w.zeros(20).u32(places[4] as u32);
            }
            w.i32(i32::from(stated)).zeros(if stated { 20 } else { 0 });
            if version < 1016 {
                w.u32(places[4] as u32);
            }
            let map = |w: &mut W, count: usize, at: u64| _ = w.i32(count as i32).u32(at as u32);
            w.fstring(self.path).u32(self.flags | 0x8000_0000);
            map(&mut w, names.len(), places[0]);
            w.zeros(if version >= 1008 { 8 } else { 0 } + 8);
            map(&mut w, self.exports.len(), places[2]);
            map(&mut w, imports.0.len(), places[1]);
            if version >= 1015 {
                let cells = places[3] - depends as u64;
                map(&mut w, 0, cells + cell as u64);
                map(&mut w, usize::from(filed.celled), cells);
            }
            w.zeros(if version >= 1014 { 4 } else { 0 });
            w.u32((places[3] - (depends - cell) as u64) as u32).zeros(16);
            w.zeros(if version >= 1018 { 8 } else { 0 } + if version < 1016 { 16 } else { 0 });
            w.i32(1).i32(self.exports.len() as i32).i32(names.len() as i32);
            for _ in 0..2 {
                w.zeros(10).fstring("");
            }
            w.zeros(4 + 4 + 4 + 4 + 4).u64(places[4] + exports.iter().map(|export| export.2.data.len() as u64).sum::<u64>());
            w.zeros(4 + 4 + 8 + 4).u64(u64::MAX);
            if version >= 1009 {
                w.i32(if tabled { places[3] as i32 } else { -1 });
            }
            w
        };
        let mut places = [head([depends as u64; 5]).at(); 5];
        for (n, len) in lens.into_iter().enumerate() {
            places[n + 1] = places[n] + len;
        }
        let mut uasset = head(places);
        maps[2] = own(places[4]);
        maps[2].zeros(depends);
        uasset.0.extend(maps.iter().flat_map(|map| &map.0));
        let mut uexp: Vec<u8> = self.exports.iter().flat_map(|export| export.data.clone()).collect();
        uexp.extend(0x9e2a_83c1u32.to_le_bytes());
        (uasset.0, uexp)
    }
}
