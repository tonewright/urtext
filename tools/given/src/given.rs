// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::path::{Path, PathBuf};

use crate::each;
use urtext_unreal::assets::Frozen;
use urtext_unreal::{archives, Departures, Game, Key, Keys, Mappings, Mounted, OnDisk, PakDepartures, Refused};

/// The options every tool takes to be given a game, a line each.
pub const OPTIONS: &str = "  <folder>                 one holding the game's paks or containers; a later one's mount over an earlier's
  @<file>                  a file of these options, one a line, its paths from its own folder
  --keys <file>            a text holding the game's keys, each 64 hex digits
  --mappings <file>        its .usmap, where its packages keep no property's name
  --under <text>           only the files whose path, but for its extension, holds this, whatever its case
  --threads <n>            how many threads read at once

How the game's engine departs from Unreal's, where it does:
  --pak-version <n>        the one version its paks state
  --bits-reordered         an entry's first word has its bits in another order
  --partly-encrypted       a byte after it says how much of the file is encrypted
  --size-first             an entry states its size before its offset
  --unstated <version>     the engine's file version of a package stating none
  --levels-flagged         a texture may state whether its levels hold their bytes
  --offsets-from-here      the offset past a pixel format counts from itself
  --longer-sections <name> a package that names this has four bytes more in each section of its meshes
  --longer-skeletons       a second map of bones follows a skeleton's own
  --bodies-apart <name>    the property by which a static mesh leaves its collision body's number out
  --level-distances <name> the property by which it says how far each of its levels is drawn
  --listed-sections        each of its sections holds a list of numbers more
  --sparse-distances       an Unreal 4 writes its distance fields as Unreal 5 does
  --frozen <at>,<size>     where a frozen shader map lists its textures, and the bytes one takes";

/// The game a command line gives.
pub struct Given {
    /// The folders its paks and containers lie in.
    pub folders: Vec<PathBuf>,
    /// What the paths asked for hold, but for their extension.
    pub under: String,
    /// How many threads read at once.
    pub threads: usize,
    keys: Keys,
    mappings: Option<PathBuf>,
    paks: PakDepartures,
    packages: Departures,
}

/// A game opened, and the containers that were refused, by name.
pub type Told = (Game<OnDisk>, Vec<(String, Refused)>);

impl Default for Given {
    fn default() -> Self {
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
        Given { folders: Vec::new(), under: String::new(), threads, keys: Keys::default(), mappings: None, paks: PakDepartures::STOCK, packages: Departures::STOCK }
    }
}

impl Given {
    /// Takes `word`, an option of [`OPTIONS`] or a folder, its value from `value`; refused where it is neither.
    pub fn take(&mut self, word: &str, value: &mut dyn FnMut() -> Result<String, String>) -> Result<(), String> {
        self.from(Path::new(""), word, value)
    }

    fn from(&mut self, folder: &Path, word: &str, value: &mut dyn FnMut() -> Result<String, String>) -> Result<(), String> {
        let (paks, packages) = (&mut self.paks, &mut self.packages);
        match word {
            "--keys" => {
                let file = folder.join(value()?);
                self.keys = Some(keys(&text(&file)?)).filter(|keys| !keys.is_empty()).ok_or_else(|| format!("{}: it holds no key, 64 hex digits", file.display()))?;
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
                let (textures, entry) = value.split_once(',').ok_or("--frozen takes two numbers, a comma between them")?;
                packages.frozen = Some(Frozen { textures: number(textures)?, entry: number(entry)? });
            }
            _ if word.starts_with("--") => return Err(format!("{word} is no option; `urtext help` lists them")),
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
                return Err("a file of options names no other".into());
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

    /// Whether the file at `path` is one asked for.
    pub fn asks(&self, path: &str) -> bool {
        let stem = || path.rsplit_once('.').map_or(path, |(stem, _)| stem);
        self.under.is_empty() || stem().as_bytes().windows(self.under.len()).any(|held| held.eq_ignore_ascii_case(self.under.as_bytes()))
    }

    /// Opens its folders, keeping the files asked for.
    pub fn open(&self) -> Result<Told, String> {
        if self.folders.is_empty() {
            return Err("name a folder of the game's paks or containers".into());
        }
        let mut held = Vec::new();
        for folder in &self.folders {
            let there = archives(listed(folder).map_err(|why| format!("{}: {why}", folder.display()))?);
            if there.is_empty() {
                return Err(format!("{}: it holds no .pak and no .utoc; folders in it are not looked in", folder.display()));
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

/// The number `text` spells, from 1 on.
pub fn number<N: std::str::FromStr + PartialOrd + From<u8>>(text: &str) -> Result<N, String> {
    text.trim().parse().ok().filter(|n| *n > N::from(0)).ok_or_else(|| format!("{text} is no number from 1"))
}

fn keys(text: &str) -> Keys {
    text.split(|c: char| !c.is_ascii_hexdigit()).filter_map(|run| run.parse::<Key>().ok()).collect()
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
