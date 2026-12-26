// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::package::{package_of, Export, Import};

/// A package that exports one animation notify, of a class it imports, and imports other packages.
#[derive(Clone, Default)]
pub struct Animation {
    /// The name of the notify's class. A Blueprint's ends in `_C`.
    pub notify: &'static str,
    /// The paths of the packages it imports.
    pub imports: Vec<&'static str>,
}

impl Animation {
    /// Returns the `.uasset` and the `.uexp`.
    pub fn package(&self) -> (Vec<u8>, Vec<u8>) {
        let mut names: Vec<&'static str> = vec!["None", "Package", "Notify", self.notify];
        names.extend(&self.imports);
        let mut imports: Vec<Import> = self.imports.iter().map(|path| Import { class: "Package", outer: 0, name: path }).collect();
        imports.push(Import { class: "None", outer: 0, name: self.notify });
        let class = -(imports.len() as i32);
        let exports = [Export { class, outer: 0, name: "Notify_0", flags: 0, data: Vec::new() }];
        package_of(&names, &imports, &exports, 1, 522, None)
    }
}
