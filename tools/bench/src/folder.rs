// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::Instant;

use read_at::OnDisk;
use urtext_iostore::{part_name, Container};
use urtext_mounted::{rank, Mounted, Rank, Reader};
use urtext_packages::{Package, Payloads, Texture, Unprep};
use urtext_pak::Pak;

use crate::asked::{Asked, Work};
use crate::told;

/// Opens the folders' paks and containers, a pass after another.
pub fn open(asked: &Asked) -> Result<(), String> {
    let (mut times, mut held) = (Vec::new(), String::new());
    for _ in 0..asked.passes {
        let from = Instant::now();
        let (mounted, refused) = mounted(asked)?;
        times.push(passed(from));
        held = format!("{} files, {refused} containers not opened", mounted.paths().count());
    }
    told(&format!("open, {} threads", asked.threads), times, &held);
    Ok(())
}

/// Reads the packages asked for, or takes their textures out, a pass after another.
pub fn read(asked: &Asked) -> Result<(), String> {
    let (mounted, _) = mounted(asked)?;
    let stems = stems(asked, &mounted)?;
    let files = files(&mounted, &stems);
    let (mut times, mut held) = (Vec::new(), String::new());
    for _ in 0..asked.passes {
        let (bytes, count) = (AtomicU64::new(0), AtomicUsize::new(0));
        let add = |n: u64| {
            bytes.fetch_add(n, Relaxed);
            count.fetch_add(1, Relaxed);
        };
        let from = Instant::now();
        match asked.work {
            Work::Textures => each(&stems, asked.threads, |work: &mut Taken, stem| {
                let mut size = 0;
                if work.texture(asked, &mounted, stem, |level| size += level.len() as u64) {
                    add(size);
                }
            }),
            _ => each(&files, asked.threads, |work: &mut Taken, file| {
                if mounted.read(file, &mut work.reader, &mut work.uexp) == Ok(true) {
                    add(work.uexp.len() as u64);
                }
            }),
        }
        times.push(passed(from));
        held = format!("{} read, {:.1} MB", count.into_inner(), bytes.into_inner() as f64 / 1e6);
    }
    let work = if matches!(asked.work, Work::Textures) { "textures" } else { "extract" };
    told(&format!("{work}, {} threads", asked.threads), times, &held);
    Ok(())
}

/// Reads the packages asked for and their textures once, and prints what they hash to.
pub fn digest(asked: &Asked) -> Result<(), String> {
    let (mounted, _) = mounted(asked)?;
    let stems = stems(asked, &mounted)?;
    let (mut work, mut whole, mut read) = (Taken::default(), crc32fast::Hasher::new(), 0);
    let files = files(&mounted, &stems);
    for file in &files {
        if mounted.read(file, &mut work.reader, &mut work.uexp) == Ok(true) {
            whole.update(&crc32fast::hash(&work.uexp).to_le_bytes());
            read += 1;
        }
    }
    println!("extract digest {:08x} over {read} of {} files", whole.finalize(), files.len());
    let (mut whole, mut textures, mut levels) = (crc32fast::Hasher::new(), 0, 0);
    for stem in &stems {
        let read = work.texture(asked, &mounted, stem, |level| {
            whole.update(&crc32fast::hash(level).to_le_bytes());
            levels += 1;
        });
        textures += usize::from(read);
    }
    println!("texture digest {:08x} over {textures} textures, {levels} levels", whole.finalize());
    Ok(())
}

fn mounted(asked: &Asked) -> Result<(Mounted<OnDisk>, usize), String> {
    let mut paks = Vec::new();
    for folder in &asked.folders {
        let listed = listed(folder).map_err(|why| format!("{}: {why}", folder.display()))?;
        paks.extend(listed.into_iter().map(|(_, at)| (at, Mutex::new(None))));
    }
    each(&paks, asked.threads, |_: &mut (), (at, slot)| {
        *slot.lock().expect("no reader failed") = opened(asked, at);
    });
    let (mut held, mut refused) = (Mounted::default(), 0);
    for (_, slot) in paks {
        match slot.into_inner().expect("no reader failed") {
            Some(Opened::Pak(source, pak)) => held.mount(source, pak),
            Some(Opened::Container(parts, container)) => held.mount_container(parts, container),
            None => refused += 1,
        }
    }
    Ok((held, refused))
}

enum Opened {
    Pak(OnDisk, Pak),
    Container(Vec<OnDisk>, Container),
}

fn opened(asked: &Asked, at: &Path) -> Option<Opened> {
    let source = OnDisk::open(at).ok()?;
    if at.extension()?.eq_ignore_ascii_case("pak") {
        let pak = Pak::open(&source, &asked.keys, asked.paks, &|_: &str| true).ok()?;
        return Some(Opened::Pak(source, pak));
    }
    let container = Container::open(&source, &asked.keys, &|_: &str| true).ok()?;
    let stem = at.file_stem()?.to_string_lossy();
    let parts = (0..container.parts()).map(|n| OnDisk::open(&at.with_file_name(part_name(&stem, n))).ok()).collect::<Option<_>>()?;
    Some(Opened::Container(parts, container))
}

fn listed(folder: &PathBuf) -> io::Result<Vec<(Rank, PathBuf)>> {
    let mut paks = Vec::new();
    for entry in std::fs::read_dir(folder)? {
        let at = entry?.path();
        if at.extension().is_some_and(|end| ["pak", "utoc"].iter().any(|kind| end.eq_ignore_ascii_case(kind))) {
            paks.push((rank(&at.file_name().unwrap_or_default().to_string_lossy()), at));
        }
    }
    paks.sort();
    Ok(paks)
}

fn stems(asked: &Asked, mounted: &Mounted<OnDisk>) -> Result<Vec<String>, String> {
    let mut stems: Vec<&str> = mounted.stems();
    stems.retain(|stem| stem.contains(&asked.under));
    // A pak's package is two files where a container's is one.
    let whole = |stem: &str| mounted.holds(&format!("{stem}.uexp"));
    if stems.iter().any(|stem| whole(stem)) {
        stems.retain(|stem| whole(stem));
    }
    stems.sort_unstable();
    let mut stems: Vec<String> = stems.into_iter().step_by(asked.every).map(String::from).collect();
    if matches!(asked.work, Work::Textures) {
        let mut work = Taken::default();
        stems.retain(|stem| work.textured(asked, mounted, stem));
    }
    if let Some(list) = &asked.list {
        std::fs::write(list, stems.join("\n")).map_err(|why| format!("the list: {why}"))?;
    }
    Ok(stems)
}

fn files(mounted: &Mounted<OnDisk>, stems: &[String]) -> Vec<String> {
    let each = |stem: &String| [".uasset", ".uexp", ".ubulk"].map(|end| format!("{stem}{end}"));
    stems.iter().flat_map(each).filter(|file| mounted.holds(file)).collect()
}

#[derive(Default)]
struct Taken {
    reader: Reader,
    uasset: Vec<u8>,
    uexp: Vec<u8>,
    ubulk: Vec<u8>,
    unprep: Unprep,
}

impl Taken {
    // Its `.uasset` alone, so that the levels are not in the system's cache before they are timed.
    fn textured(&mut self, asked: &Asked, mounted: &Mounted<OnDisk>, stem: &str) -> bool {
        let held = mounted.read(&format!("{stem}.uasset"), &mut self.reader, &mut self.uasset) == Ok(true);
        held && Package::read(&self.uasset, &asked.departures).is_ok_and(|package| package.exported("Texture2D").is_some())
    }

    fn texture(&mut self, asked: &Asked, mounted: &Mounted<OnDisk>, stem: &str, mut level: impl FnMut(&[u8])) -> bool {
        if !self.textured(asked, mounted, stem) {
            return false;
        }
        let Ok(package) = Package::read(&self.uasset, &asked.departures) else { return false };
        if mounted.read(&format!("{stem}.uexp"), &mut self.reader, &mut self.uexp) != Ok(true) {
            return false;
        }
        let Ok(Some(texture)) = Texture::read(&package, &self.uexp) else { return false };
        let apart = mounted.read(&format!("{stem}.ubulk"), &mut self.reader, &mut self.ubulk) == Ok(true);
        let payloads = Payloads { uexp: &self.uexp, ubulk: apart.then_some(&self.ubulk[..]), uptnl: None };
        for n in 0..texture.levels.len() {
            if let Ok(Some(bytes)) = texture.level(n, &payloads, &mut self.unprep) {
                level(bytes);
            }
        }
        true
    }
}

fn each<T: Sync, W: Default>(items: &[T], threads: usize, work: impl Fn(&mut W, &T) + Sync) {
    let next = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                let mut held = W::default();
                while let Some(item) = items.get(next.fetch_add(1, Relaxed)) {
                    work(&mut held, item);
                }
            });
        }
    });
}

fn passed(from: Instant) -> f64 {
    from.elapsed().as_secs_f64() * 1e3
}
