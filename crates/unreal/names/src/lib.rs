// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! How Unreal names packages, compares names and spells enumeration values. This crate reads no file.

#![warn(missing_debug_implementations)]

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
pub fn folded(name: &str) -> std::borrow::Cow<'_, str> {
    match name.bytes().any(|b| b.is_ascii_uppercase()) {
        true => std::borrow::Cow::Owned(name.to_ascii_lowercase()),
        false => std::borrow::Cow::Borrowed(name),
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
    fn a_files_path_in_a_pak_is_named_as_the_game_names_its_package() {
        let named = ["Client/Content/Body/T_Hair_D", "Engine/Content/T_Grey", "Client/Plugins/Studio/Fx/Content/T_Fx", "Client/Config/A", "Client/Saved/Content/A", "engine/content/T", "client/plugins/Fx/content/T"].map(game_path);
        assert_eq!(named, [Some("/Game/Body/T_Hair_D".into()), Some("/Engine/T_Grey".into()), Some("/Fx/T_Fx".into()), None, None, Some("/Engine/T".into()), Some("/Fx/T".into())]);
    }}
