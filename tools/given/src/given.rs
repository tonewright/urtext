// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::path::{Path, PathBuf};

use crate::each;
use urtext_unreal::assets::Frozen;
use urtext_unreal::{archives, Departures, Game, Key, Keys, Mappings, Mounted, OnDisk, PakDepartures, Refused};

/// The help text of the options that [`Given::take`] reads.
pub const OPTIONS: &str = "  <folder>                 a folder of paks or containers; files in later folders replace those in earlier ones
  @<file>                  a file with one of these options a line; its paths are relative to that file
  --keys <file>            a text file with the game's AES keys, each 64 hex digits
  --mappings <file>        the game's .usmap, needed if its packages store no property names
  --under <text>           only files whose path contains this text; case and extension are ignored
  --threads <n>            the number of threads that read at once

For a game whose engine was modified:
  --pak-version <n>        the pak version to accept, and no other
  --bits-reordered         the flag bits of a pak entry are in another order
  --partly-encrypted       a byte after the flags says how much of the file is encrypted
  --size-first             a pak entry stores its size before its offset
  --unstated <version>     the engine's file version for packages that state none (522 for 4.26 and 4.27)
  --levels-flagged         textures have a field that says whether their mips hold data
  --offsets-from-here      the offset after a texture's pixel format is relative to its own position
  --longer-sections <name> mesh sections are four bytes longer in packages whose name map contains this name
  --longer-skeletons       a second bone map follows each skeleton
  --bodies-apart <name>    the boolean property that marks a static mesh without a collision body index
  --level-distances <name> the boolean property that marks a static mesh with a draw distance for each LOD
  --listed-sections        each static mesh section has an extra list of numbers
  --sparse-distances       an Unreal 4 game stores distance fields in Unreal 5's format
  --frozen <at>,<size>     the offset of the texture list in a frozen shader map, and the size of one entry";

/// The game that a command line names, with its keys, mappings and departures from the engine.
pub struct Given {
    /// The folders that hold its paks and containers.
    pub folders: Vec<PathBuf>,
    /// Only files whose path contains this text are asked for, whatever its case and not counting the extension. Empty
    /// asks for every file.
    pub under: String,
    /// The number of threads that read at once. By default, as many as the machine runs in parallel.
    pub threads: usize,
    keys: Keys,
    mappings: Option<PathBuf>,
    paks: PakDepartures,
    packages: Departures,
}

/// An open game, and each pak or container that was refused, with the reason.
pub type Told = (Game<OnDisk>, Vec<(String, Refused)>);

impl Default for Given {
    fn default() -> Self {
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
        Given { folders: Vec::new(), under: String::new(), threads, keys: Keys::default(), mappings: None, paks: PakDepartures::STOCK, packages: Departures::STOCK }
    }
}

impl Given {
    /// Reads one word of a command line: an option of [`OPTIONS`], whose value `value` returns, a folder, or `@` and a
    /// file of options. Fails if the option is unknown or its value is invalid.
    pub fn take(&mut self, word: &str, value: &mut dyn FnMut() -> Result<String, String>) -> Result<(), String> {
        self.from(Path::new(""), word, value)
    }

    fn from(&mut self, folder: &Path, word: &str, value: &mut dyn FnMut() -> Result<String, String>) -> Result<(), String> {
        let (paks, packages) = (&mut self.paks, &mut self.packages);
        match word {
            "--keys" => {
                let file = folder.join(value()?);
                self.keys = Some(keys(&text(&file)?)).filter(|keys| !keys.is_empty()).ok_or_else(|| format!("{}: no key found; a key is 64 hex digits", file.display()))?;
            }
            "--mappings" => self.mappings = Some(folder.join(value()?)),
            "--under" => self.under = value()?,
            "--threads" => self.threads = number(&value()?)?,
            "--pak-version" => paks.version = Some(number(&value()?)?),
            "--bits-reordered" => paks.bits_reordered = true,
            "--partly-encrypted" => paks.partly_encrypted = true,
            "--size-first" => paks.size_first = true,
            "--unstated" => packages.unstated = Some(number(&value()?)?),
            "--levels-flagged" => packages.levels_flagged = true,
            "--offsets-from-here" => packages.offsets_from_here = true,
            "--longer-sections" => packages.longer_sections = Some(value()?.into()),
            "--longer-skeletons" => packages.longer_skeletons = true,
            "--bodies-apart" => packages.bodies_apart = Some(value()?.into()),
            "--level-distances" => packages.level_distances = Some(value()?.into()),
            "--listed-sections" => packages.listed_sections = true,
            "--sparse-distances" => packages.sparse_distances = true,
            "--frozen" => {
                let value = value()?;
                let (textures, entry) = value.split_once(',').ok_or("--frozen takes two numbers separated by a comma")?;
                packages.frozen = Some(Frozen { textures: number(textures)?, entry: number(entry)? });
            }
            _ if word.starts_with("--") => return Err(format!("unknown option {word}; `help` lists the options")),
            _ => match word.strip_prefix('@') {
                Some(file) => {
                    let file = folder.join(file);
                    self.lines(file.parent().unwrap_or(folder), &text(&file)?).map_err(|why| format!("{}: {why}", file.display()))?;
                }
                None => self.folders.push(folder.join(word)),
            },
        }
        Ok(())
    }

    fn lines(&mut self, folder: &Path, text: &str) -> Result<(), String> {
        for line in text.lines().map(str::trim).filter(|line| !line.is_empty() && !line.starts_with('#')) {
            if line.starts_with('@') {
                return Err("an options file cannot include another".into());
            }
            let (word, mut rest) = match line.split_once(char::is_whitespace) {
                Some((word, rest)) if word.starts_with("--") => (word, Some(rest.trim().to_string())),
                _ => (line, None),
            };
            self.from(folder, word, &mut || rest.take().ok_or_else(|| format!("{word} takes a value")))?;
            if rest.is_some() {
                return Err(format!("{word} takes no value"));
            }
        }
        Ok(())
    }

    /// Returns whether the file at `path` is asked for.
    pub fn asks(&self, path: &str) -> bool {
        self.under.is_empty() || stem(path).as_bytes().windows(self.under.len()).any(|held| held.eq_ignore_ascii_case(self.under.as_bytes()))
    }

    /// Opens the paks and containers in the folders, with only the files asked for. Fails if no folder is named, one
    /// cannot be read or holds none, or the mappings cannot be read.
    pub fn open(&self) -> Result<Told, String> {
        if self.folders.is_empty() {
            return Err("give at least one folder of paks or containers".into());
        }
        let mut held = Vec::new();
        for folder in &self.folders {
            let there = archives(listed(folder).map_err(|why| format!("{}: {why}", folder.display()))?);
            if there.is_empty() {
                return Err(format!("{}: no .pak or .utoc file here; subfolders are not searched", folder.display()));
            }
            held.extend(there);
        }
        let opened = each(&held, self.threads, |_: &mut (), archive| archive.open(&self.keys, self.paks, &|path: &str| self.asks(path)));
        let (mut files, mut refused) = (Mounted::default(), Vec::new());
        for (archive, opened) in held.into_iter().zip(opened) {
            match opened {
                Ok(()) => files.mount(archive),
                Err(why) => refused.push((archive.name().to_string(), why)),
            }
        }
        let game = Game::new(files, self.packages.clone());
        let Some(at) = &self.mappings else { return Ok((game, refused)) };
        let told = |why: &dyn std::fmt::Display| format!("{}: {why}", at.display());
        let mappings = Mappings::read(&std::fs::read(at).map_err(|why| told(&why))?).map_err(|why| told(&why))?;
        Ok((game.with_mappings(mappings), refused))
    }
}

fn listed(folder: &Path) -> std::io::Result<Vec<(String, OnDisk)>> {
    let mut files = Vec::new();
    for entry in std::fs::read_dir(folder)? {
        let at = entry?.path();
        if at.extension().is_some_and(|end| ["pak", "utoc", "ucas"].iter().any(|kind| end.eq_ignore_ascii_case(kind))) {
            files.push((at.file_name().unwrap_or_default().to_string_lossy().into_owned(), OnDisk::open(&at)?));
        }
    }
    Ok(files)
}

fn text(file: &Path) -> Result<String, String> {
    std::fs::read_to_string(file).map_err(|why| format!("{}: {why}", file.display()))
}

/// Parses a number of 1 or more. Fails if `text` is anything else.
pub fn number<N: std::str::FromStr + PartialOrd + From<u8>>(text: &str) -> Result<N, String> {
    text.trim().parse().ok().filter(|n| *n > N::from(0)).ok_or_else(|| format!("{text} is not a number of 1 or more"))
}

fn keys(text: &str) -> Keys {
    text.split(|c: char| !c.is_ascii_hexdigit()).filter_map(|run| run.parse::<Key>().ok()).collect()
}

/// Returns `path` up to its last `.`, or all of it if it has none.
pub fn stem(path: &str) -> &str {
    path.rsplit_once('.').map_or(path, |(stem, _)| stem)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_of_options_is_a_line_each_its_folders_beside_it_and_one_that_says_nothing_known_is_refused() {
        let mut given = Given::default();
        let lines = "# a game\n--bits-reordered\n\n--unstated  522\r\n--longer-sections A Name\n--frozen 176,32\nIts Paks/Base\n--under T_Hair\n";
        given.lines(Path::new("games"), lines).expect("reads");
        assert_eq!(given.folders, [Path::new("games").join("Its Paks/Base")]);
        assert_eq!((given.paks.bits_reordered, given.paks.size_first, given.packages.unstated), (true, false, Some(522)));
        assert_eq!((given.packages.longer_sections.as_deref(), given.packages.frozen.as_ref().map(|frozen| (frozen.textures, frozen.entry))), (Some("A Name"), Some((176, 32))));
        for line in ["--unstated", "--unstated 0", "--unstated x", "--size-first 1", "--frozen 176", "--size", "@another"] {
            assert!(given.lines(Path::new(""), line).is_err(), "{line}");
        }
    }

    #[test]
    fn a_file_asked_for_holds_the_text_before_its_extension_whatever_its_case() {
        let given = Given { under: "Hair/T_".into(), ..Given::default() };
        assert_eq!(["Game/hair/t_Red.uexp", "Game/Hair.t_", "Hair/T.T_a", "T_"].map(|path| given.asks(path)), [true, false, false, false]);
        assert!(Given::default().asks("any"));
    }

    #[test]
    fn keys_are_every_run_of_64_hex_digits_a_text_holds() {
        let (key, other) = ("0aF".repeat(22), "1".repeat(64));
        assert_eq!(keys(&format!("main=0x{},{}\n{other}; short 12ab {other}0", &key[..64], &key[..63])).len(), 2);
    }
}
