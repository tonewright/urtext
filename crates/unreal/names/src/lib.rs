// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! How Unreal names a package and compares two names, apart from the readers of its files, so a table naming the
//! game's files is read where no file of the game is.

#![warn(missing_debug_implementations)]

/// The path the game names a package by (`/Game/…/T_Hair_D`) from its file's path in a pak, without its extension
/// (`Client/Content/…/T_Hair_D`): under a project's, the engine's or a plugin's `Content` folder,
/// whatever its case; none elsewhere.
pub fn game_path(file: &str) -> Option<String> {
    game_spelling(file).map(|parts| parts.concat())
}

/// [`game_path`] as the parts it joins, borrowed from `file`: what a reader keys a name by without joining it.
pub fn game_spelling(file: &str) -> Option<[&str; 4]> {
    game_parts(file).map(|(root, rest)| ["/", root, "/", rest])
}

/// [`game_path`] in two parts borrowed from `file`: the root the game names the package under (`Game`, `Engine` or
/// a plugin's name) and the rest of its path.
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

// `text` before and after the first of `at` where `mark` lies, whatever its case.
fn parted<'t>(text: &'t str, mut at: impl Iterator<Item = (usize, &'t str)>, mark: &str) -> Option<(&'t str, &'t str)> {
    at.find_map(|(at, _)| text.get(at..at + mark.len()).filter(|held| one_name(held, mark)).map(|_| (&text[..at], &text[at + mark.len()..])))
}

/// Whether two names are one as the engine compares them: letter by letter whatever their case.
pub fn one_name(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

/// `name` as [`one_name`] compares it, its case folded, the text a key of it is taken of.
pub fn folded(name: &str) -> std::borrow::Cow<'_, str> {
    match name.bytes().any(|b| b.is_ascii_uppercase()) {
        true => std::borrow::Cow::Owned(name.to_ascii_lowercase()),
        false => std::borrow::Cow::Borrowed(name),
    }
}

/// The value an enumeration's name spells, the word after its `::` (`EBlendMode::BLEND_Masked` is `BLEND_Masked`).
pub fn enumerated(name: &str) -> &str {
    name.rsplit_once("::").map_or(name, |(_, value)| value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_files_path_in_a_pak_is_named_as_the_game_names_its_package() {
        let named = ["Client/Content/Body/T_Hair_D", "Engine/Content/T_Grey", "Client/Plugins/Studio/Fx/Content/T_Fx", "Client/Config/A", "Client/Saved/Content/A", "engine/content/T", "client/plugins/Fx/content/T"].map(game_path);
        assert_eq!(named, [Some("/Game/Body/T_Hair_D".into()), Some("/Engine/T_Grey".into()), Some("/Fx/T_Fx".into()), None, None, Some("/Engine/T".into()), Some("/Fx/T".into())]);
    }

    #[test]
    fn a_name_folds_to_the_text_the_engine_compares() {
        assert_eq!((folded("MI_Face"), folded("mi_face")), ("mi_face".into(), std::borrow::Cow::Borrowed("mi_face")));
    }
}
