// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! How Unreal names packages and their files, compares names and spells enumeration values. This crate reads no file.

#![warn(missing_debug_implementations)]

use std::borrow::Cow;

/// The extensions of a package's own file: a package, and a level.
pub const PACKAGES: [&str; 2] = [".uasset", ".umap"];

/// The extension of the file that holds a package's objects.
pub const OBJECTS: &str = ".uexp";
/// The extension of the file that holds a package's bulk data.
pub const BULK: &str = ".ubulk";
/// The extension of the file that holds bulk data which a game may leave out.
pub const OPTIONAL_BULK: &str = ".uptnl";
/// The extension of the file that holds bulk data which the engine maps into memory.
pub const MAPPED_BULK: &str = ".m.ubulk";

/// The extensions of the files that hold the rest of a package.
pub const PARTS: [&str; 4] = [OBJECTS, BULK, OPTIONAL_BULK, MAPPED_BULK];

/// Returns the name whose text in a package's name map is `text` as the engine spells it. `number` is as the package stores
/// it beside the text: 0 for none, and else one more than the number shown.
pub fn numbered(text: &str, number: u32) -> Cow<'_, str> {
    match number {
        0 => text.into(),
        n => [text, "_", &(n - 1).to_string()].concat().into(),
    }
}

/// Returns the path of a package's own file without its extension, or `None` for any other file.
pub fn package_stem(path: &str) -> Option<&str> {
    PACKAGES.iter().find_map(|end| without(path, end))
}

/// Returns the path of a file that holds a [part](PARTS) of a package without its extension, or `None` for any other
/// file.
pub fn part_stem(path: &str) -> Option<&str> {
    // The last ends like another.
    PARTS.iter().rev().find_map(|end| without(path, end))
}

fn without<'p>(path: &'p str, end: &str) -> Option<&'p str> {
    let (stem, held) = path.split_at_checked(path.len().checked_sub(end.len())?)?;
    one_name(held, end).then_some(stem)
}

/// Returns the name the game gives a package (`/Game/…/T_Hair_D`) from the path of its file without the extension
/// (`Client/Content/…/T_Hair_D`). Returns `None` outside the `Content` folder of the project, the engine or a plugin.
/// Folders are matched ignoring ASCII case.
pub fn game_path(file: &str) -> Option<String> {
    game_spelling(file).map(|parts| parts.concat())
}

/// Returns the parts that [`game_path`] joins, borrowed from `file`, to look a name up without building the string.
pub fn game_spelling(file: &str) -> Option<[&str; 4]> {
    game_parts(file).map(|(root, rest)| ["/", root, "/", rest])
}

/// Returns the name of [`game_path`] in two parts borrowed from `file`: its root (`Game`, `Engine` or a plugin's name)
/// and the path below it.
pub fn game_parts(file: &str) -> Option<(&str, &str)> {
    if let Some((_, rest)) = parted(file, file.match_indices('/').take(1), "/Content/").filter(|(head, _)| one_name(head, "Engine")) {
        return Some(("Engine", rest));
    }
    let (head, rest) = parted(file, file.match_indices('/'), "/Content/")?;
    match parted(head, head.rmatch_indices('/'), "/Plugins/") {
        Some((_, plugin)) => Some((plugin.rsplit('/').next()?, rest)),
        None if !head.contains('/') => Some(("Game", rest)),
        None => None,
    }
}

fn parted<'t>(text: &'t str, mut at: impl Iterator<Item = (usize, &'t str)>, mark: &str) -> Option<(&'t str, &'t str)> {
    at.find_map(|(at, _)| text.get(at..at + mark.len()).filter(|held| one_name(held, mark)).map(|_| (&text[..at], &text[at + mark.len()..])))
}

/// Whether `a` and `b` are the same name to the engine, which ignores ASCII case.
pub fn one_name(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

/// Returns `name` with its ASCII letters in lower case, so that names equal by [`one_name`] become equal keys.
pub fn folded(name: &str) -> Cow<'_, str> {
    match name.bytes().any(|b| b.is_ascii_uppercase()) {
        true => Cow::Owned(name.to_ascii_lowercase()),
        false => Cow::Borrowed(name),
    }
}

/// Returns an enumeration value without the name of its enumeration: `BLEND_Masked` for `EBlendMode::BLEND_Masked`.
pub fn enumerated(name: &str) -> &str {
    name.rsplit_once("::").map_or(name, |(_, value)| value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_package_and_its_parts_share_a_stem_whatever_the_case() {
        for (path, package, part) in [
            ("a/T_1.uasset", Some("a/T_1"), None),
            ("a/L.UMAP", Some("a/L"), None),
            ("a/T_1.uexp", None, Some("a/T_1")),
            ("a/T_1.m.ubulk", None, Some("a/T_1")),
            ("a/T.b.UBULK", None, Some("a/T.b")),
            ("a/Élan.ini", None, None),
            ("é", None, None),
        ] {
            assert_eq!((package_stem(path), part_stem(path)), (package, part), "{path}");
        }
    }

    #[test]
    fn a_files_path_in_a_pak_is_named_as_the_game_names_its_package() {
        let named = ["Client/Content/Body/T_Hair_D", "Engine/Content/T_Grey", "Client/Plugins/Studio/Fx/Content/T_Fx", "Client/Config/A", "Client/Saved/Content/A", "engine/content/T", "client/plugins/Fx/content/T"].map(game_path);
        assert_eq!(named, [Some("/Game/Body/T_Hair_D".into()), Some("/Engine/T_Grey".into()), Some("/Fx/T_Fx".into()), None, None, Some("/Engine/T".into()), Some("/Fx/T".into())]);
    }
}
