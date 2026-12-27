// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

/// Which objects an index lists. Every other object can still be read, by its file and number.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Wanted {
    // In order, each once.
    pub(crate) classes: Vec<i32>,
    pub(crate) paths: bool,
}

impl Wanted {
    /// Lists the objects of `classes`, the engine's numbers: 28 for `Texture2D`, 43 for `Mesh`.
    pub fn new(classes: impl IntoIterator<Item = i32>) -> Wanted {
        let mut classes: Vec<_> = classes.into_iter().collect();
        classes.sort_unstable();
        classes.dedup();
        Wanted { classes, paths: false }
    }

    /// Also lists every object that an asset bundle gives a path, of any class, with that path.
    pub fn with_paths(self) -> Wanted {
        Wanted { paths: true, ..self }
    }

    pub(crate) fn has(&self, class: i32) -> bool {
        self.classes.binary_search(&class).is_ok()
    }
}
