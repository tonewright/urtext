// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The repository as its rules see it: its crates by layer and its files, for the tests that hold `CLAUDE.md`.

use std::path::{Path, PathBuf};

/// The layers, the first using nothing below it.
pub const LAYERS: [&str; 2] = ["base", "unreal"];

/// The most lines of code a crate holds, its tests aside.
pub const CRATE_CEILING: usize = 5_000;

/// The most lines of code a file holds.
pub const FILE_CEILING: usize = 500;

/// The most characters of text a doc holds outside its code blocks.
pub const DOC_CEILING: usize = 24_000;

/// The most lines a doc holds.
pub const DOC_LINES: usize = 200;

/// The most characters a doc's status holds.
pub const STATUS_CEILING: usize = 300;

/// A crate of a layer.
#[derive(Debug)]
pub struct Crate {
    /// Its layer's place in [`LAYERS`].
    pub layer: usize,
    /// Its package's name.
    pub name: String,
    /// Its folder, from the repository's root.
    pub folder: PathBuf,
    /// The crates its library names, as its manifest spells them.
    pub uses: Vec<String>,
}

/// The repository's root.
pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).ancestors().nth(2).expect("a crate two folders down").to_path_buf()
}

/// Every crate under `crates/`, its layer the folder it lies in; an error naming a folder that is no layer.
pub fn crates() -> Result<Vec<Crate>, String> {
    let mut out = Vec::new();
    for layer in folders(&root().join("crates")) {
        let word = name(&layer);
        let at = LAYERS.iter().position(|named| *named == word).ok_or_else(|| format!("crates/{word} is no layer"))?;
        for folder in folders(&layer) {
            let manifest = std::fs::read_to_string(folder.join("Cargo.toml")).map_err(|why| format!("{}: {why}", folder.display()))?;
            let (package, uses) = read(&manifest);
            out.push(Crate { layer: at, name: package, folder: relative(&folder), uses });
        }
    }
    Ok(out)
}

fn read(manifest: &str) -> (String, Vec<String>) {
    let (mut section, mut package, mut uses) = ("", String::new(), Vec::new());
    for line in manifest.lines().map(str::trim).filter(|line| !line.starts_with('#')) {
        if line.starts_with('[') {
            section = line;
            if let Some((table, name)) = line.trim_end_matches(']').rsplit_once("dependencies.") {
                if !table.ends_with("dev-") {
                    uses.push(name.to_string());
                }
            }
        } else if let Some((key, value)) = line.split_once('=') {
            match section {
                "[package]" if key.trim() == "name" => package = value.trim().trim_matches('"').to_string(),
                _ if ships(section) => uses.push(renamed(value).unwrap_or(key.trim().trim_end_matches(".workspace")).to_string()),
                _ => {}
            }
        }
    }
    (package, uses)
}

fn ships(section: &str) -> bool {
    section.ends_with("dependencies]") && !section.ends_with("dev-dependencies]")
}

fn renamed(value: &str) -> Option<&str> {
    value.split_once("package")?.1.split('"').nth(1)
}

/// Every file of the repository git would hold that ends in one of `ends`, from the root, sorted.
pub fn files(ends: &[&str]) -> Vec<PathBuf> {
    let mut out = Vec::new();
    walk(&root(), &mut out);
    let mut out: Vec<PathBuf> = out.iter().filter(|at| ends.iter().any(|end| name(at).ends_with(end))).map(|at| relative(at)).collect();
    out.sort();
    out
}

fn walk(folder: &Path, into: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path()) {
        match entry.is_dir() {
            true if ["target", "local", ".git"].contains(&name(&entry).as_str()) => {}
            true => walk(&entry, into),
            false => into.push(entry),
        }
    }
}

fn folders(at: &Path) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = std::fs::read_dir(at).into_iter().flatten().flatten().map(|entry| entry.path()).filter(|entry| entry.is_dir()).collect();
    out.sort();
    out
}

fn name(at: &Path) -> String {
    at.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

fn relative(at: &Path) -> PathBuf {
    at.strip_prefix(root()).unwrap_or(at).to_path_buf()
}

/// A path as the lists spell it, `/` between its folders.
pub fn spelled(at: &Path) -> String {
    at.to_string_lossy().replace('\\', "/")
}

/// The text of a file of the repository.
pub fn text(at: &Path) -> String {
    std::fs::read_to_string(root().join(at)).unwrap_or_default()
}

/// The lines of `rust` that hold code: neither blank nor a comment alone.
pub fn code_lines(rust: &str) -> usize {
    rust.lines().map(str::trim).filter(|line| !line.is_empty() && !line.starts_with("//")).count()
}

/// The characters of `markdown` outside its code blocks.
pub fn doc_text(markdown: &str) -> usize {
    markdown.split("```").step_by(2).map(|text| text.chars().count()).sum()
}

/// The paragraph a doc's status is, without its mark; `None` where it opens with none.
pub fn status(markdown: &str) -> Option<String> {
    let opening = markdown.split("\n\n").nth(1)?;
    Some(opening.strip_prefix("**Status:** ")?.replace('\n', " "))
}

/// Whether the file at `at` is a test's or a fixture's, by its name or a folder's.
pub fn tests(at: &Path) -> bool {
    at.components().any(|part| {
        let part = part.as_os_str().to_string_lossy();
        let stem = part.trim_end_matches(".rs");
        ["tests", "unreal-fixtures", "kraken-fixtures", "bench", "spoilt", "fuzz", "examples"].contains(&stem) || stem.ends_with("_tests")
    })
}
